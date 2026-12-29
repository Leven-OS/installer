// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Facts about a running Linux, also from inside Flatpak
use serde_json::Value;
use std::path::Path;
use std::process::Command;

/// Flatpak hides /sys/firmware, but not the devices the kernel makes only on UEFI
pub fn uefi() -> bool { ["/sys/firmware/efi", "/sys/bus/platform/devices/efivars.0"].iter().any(|d| Path::new(d).exists()) }

pub fn system() -> String {
    // In Flatpak /etc belongs to the runtime, the real one is in /run/host
    let t = ["/run/host/os-release", "/etc/os-release"].iter().find_map(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    t.lines().find_map(|r| r.strip_prefix("NAME=")).map(|n| n.trim_matches('"').to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Linux".into())
}

pub fn disks() -> Result<Value, String> {
    let o = Command::new("lsblk").args(["-J", "-b", "-o", "MAJ:MIN,NAME,PATH,TYPE,SIZE,MODEL,TRAN,RM,RO,PTTYPE,FSTYPE,LABEL,PARTTYPE,START,MOUNTPOINTS,UUID,PARTLABEL,SERIAL,WWN,PTUUID"]).env("LC_ALL", "C.UTF-8").output().map_err(|e| format!("lsblk: {e}"))?;
    if !o.status.success() { return Err(format!("lsblk: {}", String::from_utf8_lossy(&o.stderr).trim())) }
    let mut v: Value = serde_json::from_slice(&o.stdout).map_err(|e| format!("lsblk: {e}"))?;
    if !Path::new("/run/udev/data").is_dir() { return Err("udev".into()) }
    for d in v["blockdevices"].as_array_mut().into_iter().flatten() { supplement(d, &|n| std::fs::read_to_string(format!("/run/udev/data/b{n}")).unwrap_or_default()) }
    Ok(v)
}

const UDISKS: &str = "org.freedesktop.UDisks2";
type Bus = zbus::blocking::Connection;
fn object<'a>(bus: &Bus, device: &str, interface: &'a str) -> Result<zbus::blocking::Proxy<'a>, String> {
    let name = device.rsplit('/').next().unwrap_or("").to_string();
    zbus::blocking::Proxy::new(bus, UDISKS, format!("/org/freedesktop/UDisks2/block_devices/{name}"), interface).map_err(|_| "udisks".into())
}
const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
/// Seen by the service outside, in Flatpak lsblk knows only what is mounted in the sandbox
fn mounted(bus: &Bus, device: &str) -> Vec<String> {
    let points: Vec<Vec<u8>> = object(bus, device, FILESYSTEM).and_then(|p| p.get_property("MountPoints").map_err(|e| e.to_string())).unwrap_or_default();
    points.iter().map(|p| String::from_utf8_lossy(p).trim_end_matches('\0').to_string()).collect()
}

/// Disks as in disks(), with what is mounted from them outside the sandbox
pub fn removable() -> Result<Value, String> {
    let mut v = disks()?;
    let bus = Bus::system().map_err(|_| "udisks")?;
    // The service has to be there, otherwise nothing could be written later
    zbus::blocking::Proxy::new(&bus, UDISKS, "/org/freedesktop/UDisks2/Manager", "org.freedesktop.UDisks2.Manager").and_then(|p| p.get_property::<String>("Version")).map_err(|_| "udisks")?;
    fn add(bus: &Bus, d: &mut Value) {
        let mut all: Vec<Value> = d["mountpoints"].as_array().cloned().unwrap_or_default();
        all.extend(mounted(bus, d["path"].as_str().unwrap_or("")).into_iter().map(Value::from));
        d["mountpoints"] = all.into();
        for o in d["children"].as_array_mut().into_iter().flatten() { add(bus, o) }
    }
    for d in v["blockdevices"].as_array_mut().into_iter().flatten().filter(|d| d["rm"] == true) { add(&bus, d) }
    Ok(v)
}

impl crate::stick::Device for std::fs::File {
    fn flush_all(&mut self) -> std::io::Result<()> { self.sync_data() }
    fn forget(&mut self) {
        use std::os::fd::AsRawFd;
        unsafe { libc::posix_fadvise(self.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
    }
}

/// The system service opens the drive and asks for the password, this program never gets more than the one drive
pub fn write(job: &crate::stick::Job) -> Result<(), String> {
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedFd, Value as V};
    let refused = |e: zbus::Error| match &e {
        zbus::Error::MethodError(n, ..) if n.contains("NotAuthorized") => "stick-denied".to_string(),
        zbus::Error::MethodError(n, ..) if n.contains("Busy") => "stick-inUse".into(),
        _ => { eprintln!("udisks: {e}"); "stick-inUse".to_string() }
    };
    let mut image = std::fs::File::open(&job.image).map_err(|_| "stick-image")?;
    let drive = crate::chosen(job)?;
    let bus = Bus::system().map_err(|_| "udisks")?;
    let all = removable()?;
    let d = all["blockdevices"].as_array().into_iter().flatten().find(|d| d["path"] == job.id.as_str()).ok_or("stick-gone")?;
    for o in std::iter::once(d).chain(d["children"].as_array().into_iter().flatten()) {
        let path = o["path"].as_str().unwrap_or("");
        for _ in mounted(&bus, path) { object(&bus, path, FILESYSTEM)?.call::<_, _, ()>("Unmount", &(HashMap::<&str, V>::new(),)).map_err(refused)? }
    }
    // Exclusive: refused when anything on the drive is still in use, whatever we know about it
    let options = HashMap::from([("flags", V::from(libc::O_EXCL))]);
    let fd: OwnedFd = object(&bus, &job.id, BLOCK)?.call("OpenDevice", &("rw", options)).map_err(refused)?;
    let mut device = std::fs::File::from(std::os::fd::OwnedFd::from(fd));
    crate::stick::write(&mut image, &mut device, drive["extent"].as_u64().unwrap_or(0), job, &mut crate::reporter(crate::say))
}

/// lsblk in Flatpak does not ask udev what is on the partitions, so its records are read here
fn supplement(d: &mut Value, record: &dyn Fn(&str) -> String) {
    let t = record(d["maj:min"].as_str().unwrap_or("").trim());
    for (key, name) in [("pttype", "ID_PART_TABLE_TYPE"), ("ptuuid", "ID_PART_TABLE_UUID"), ("fstype", "ID_FS_TYPE"), ("label", "ID_FS_LABEL"), ("uuid", "ID_FS_UUID"), ("parttype", "ID_PART_ENTRY_TYPE"), ("partlabel", "ID_PART_ENTRY_NAME"), ("wwn", "ID_WWN")] {
        if !d[key].as_str().unwrap_or("").is_empty() { continue }
        if let Some(v) = t.lines().find_map(|r| r.strip_prefix("E:")?.strip_prefix(name)?.strip_prefix('=')) { d[key] = v.into() }
    }
    for o in d["children"].as_array_mut().into_iter().flatten() { supplement(o, record) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use leven_installer_rules::drives;
    use serde_json::json;
    #[test]
    fn records_say_what_lsblk_in_flatpak_does_not() {
        let gib = drives::GIB;
        let mut d = json!({"maj:min": "259:0", "name": "nvme0n1", "path": "/dev/nvme0n1", "type": "disk", "size": 500 * gib, "tran": "nvme", "rm": false, "pttype": null, "fstype": null, "children": [
            {"maj:min": "259:1", "type": "part", "path": "/dev/nvme0n1p1", "start": 2048, "size": gib, "fstype": null, "parttype": null},
            {"maj:min": "259:2", "type": "part", "path": "/dev/nvme0n1p2", "start": 4 * gib / 512, "size": 100 * gib, "fstype": null, "parttype": null}]});
        supplement(&mut d, &|n| match n {
            "259:0" => "S:disk/by-id/x\nE:ID_PART_TABLE_TYPE=gpt\nE:ID_PART_TABLE_UUID=u\n",
            "259:1" => "E:ID_FS_TYPE=vfat\nE:ID_PART_ENTRY_TYPE=c12a7328-f81f-11d2-ba4b-00a0c93ec93b\n",
            "259:2" => "E:ID_FS_TYPE_OLD=x\nE:ID_FS_TYPE=ntfs\n",
            _ => "",
        }.into());
        let p = drives::description(&d, true).unwrap();
        assert_eq!((p["windows"].as_bool(), p["vacant"].as_str()), (Some(true), Some("")));
    }
}
