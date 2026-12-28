// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! What disks exist and what may be done with them; pure computation over lsblk output
use serde_json::{json, Value};

pub const GIB: u64 = 1 << 30;
pub const MINIMUM: u64 = 40 * GIB;
const ESP: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
const SECTOR: u64 = 512;

fn text<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("").trim() }
fn number(v: &Value, k: &str) -> u64 { v[k].as_u64().or_else(|| v[k].as_str().and_then(|s| s.parse().ok())).unwrap_or(0) }
/// Label of new partitions until install finishes, so space is reused after power loss
pub const UNFINISHED_LABEL: &str = "leven-installation";
pub fn is_unfinished(o: &Value) -> bool { text(o, "partlabel") == UNFINISHED_LABEL }
fn partitions(d: &Value) -> Vec<&Value> { on_disk(d).into_iter().filter(|o| !is_unfinished(o)).collect() }
fn on_disk(d: &Value) -> Vec<&Value> { d["children"].as_array().map(|c| c.iter().filter(|o| text(o, "type") == "part").collect()).unwrap_or_default() }

/// A partition with this UUID exists and is not from an unfinished install
pub fn done_partition(everything: &Value, uuid: &str) -> bool { everything["blockdevices"].as_array().into_iter().flatten().any(|d| partitions(d).iter().any(|o| text(o, "uuid") == uuid)) }

/// Largest contiguous free space: start and size in bytes, aligned to 1 MiB
pub fn is_vacant(d: &Value) -> (u64, u64) {
    const M: u64 = 1 << 20;
    let end = number(d, "size").saturating_sub(M);
    let mut taken: Vec<(u64, u64)> = partitions(d).iter().map(|o| { let z = number(o, "start") * SECTOR; (z, z + number(o, "size")) }).collect();
    taken.push((end, end));
    taken.sort();
    let (mut od, mut best) = (M, (0, 0));
    for (z, k) in taken {
        let start_at = od.div_ceil(M) * M;
        let piece = z.min(end).saturating_sub(start_at) / M * M;
        if piece > best.1 { best = (start_at, piece) }
        od = od.max(k);
    }
    best
}

pub fn esp(d: &Value) -> Option<String> { partitions(d).iter().find(|o| text(o, "parttype") == ESP).map(|o| text(o, "path").to_string()) }

/// One disk for the installer window, or nothing if it should not be shown
pub fn description(d: &Value, uefi: bool) -> Option<Value> {
    if text(d, "type") != "disk" || number(d, "size") < 4 * GIB { return None }
    let name = text(d, "name");
    if ["zram", "loop", "sr", "fd", "ram"].iter().any(|z| name.starts_with(z)) { return None }
    let o = partitions(d);
    let ours = |v: &Value| text(v, "label").starts_with("LEVEN") && text(v, "fstype") != "btrfs" && text(v, "fstype") != "ext4";
    if ours(d) || o.iter().any(|x| ours(x)) || text(d, "tran") == "usb" || d["rm"].as_bool() == Some(true) { return None }

    let fs = |f: &str| o.iter().any(|x| text(x, "fstype").eq_ignore_ascii_case(f));
    let bitlocker = fs("BitLocker");
    // A plain NTFS data disk is not Windows, which always has an msr or boot partition too
    let windows = bitlocker || fs("ntfs") && (o.iter().any(|x| text(x, "parttype") == "e3c9e316-0b5c-4db8-817d-f92df00215ae") || esp(d).is_some());
    let linux = ["ext4", "btrfs", "xfs", "crypto_LUKS", "LVM2_member"].iter().any(|f| fs(f));
    // Disk group: erasing one loses the others; last three are Windows dynamic disks and spaces
    let in_group = |x: &Value| text(x, "fstype").ends_with("_member") || ["bcache", "ceph_bluestore"].contains(&text(x, "fstype"))
        || ["5808c8aa-7e8f-42e0-85d2-e1e90434cfb3", "af9b60a0-1431-4f62-bc68-3311714a69ad", "e75caf8f-f680-4cee-afa3-b001e56efc2d", "0x42"].contains(&text(x, "parttype"));
    let group = in_group(d) || on_disk(d).iter().any(|x| in_group(x));
    let is_complex = group || o.is_empty() && !text(d, "fstype").is_empty();
    let is_used = |v: &Value| v["mountpoints"].as_array().is_some_and(|m| m.iter().any(|x| x.as_str().is_some_and(|s| !s.is_empty())));
    let attached = is_used(d) || on_disk(d).iter().any(|x| is_used(x));

    let shared_reason = if !uefi { "bios" } else if attached { "inUse-se" } else { "" };
    let entire = if !shared_reason.is_empty() { shared_reason } else if number(d, "size") < MINIMUM { "too-small" } else if group { "group" } else { "" };
    let (_, spots) = is_vacant(d);
    let vacant = if !shared_reason.is_empty() { shared_reason } else if is_complex { "is_complex" } else if o.is_empty() { "blank" } else if text(d, "pttype") != "gpt" { "former-table" }
        else if esp(d).is_none() { "without-bootloader" } else if linux { "differs-linux" } else if spots < MINIMUM { "low-spots" } else { "" };
    Some(json!({ "id": text(d, "path"), "label": text(d, "model"), "extent": number(d, "size"), "is_vacant": spots, "windows": windows, "bitlocker": bitlocker, "linux": linux,
        "blank": on_disk(d).is_empty() && !is_complex && d["unknown"] != true, "fingerprint": fingerprint(d), "entire": entire, "vacant": vacant }))
}

/// Flash drives the installer may be written to. Only what the drive itself calls removable: an external disk
/// with somebody's backups is not offered, and neither is a drive the running system uses
pub fn sticks(lsblk: &Value, need: u64) -> Vec<Value> {
    let ordinary = |v: &Value| v["mountpoints"].as_array().is_none_or(|m| m.iter().filter_map(|x| x.as_str()).all(|p| p.is_empty() || ["/media/", "/run/media/", "/mnt/"].iter().any(|z| p.starts_with(z))));
    fn everything<'a>(v: &'a Value, out: &mut Vec<&'a Value>) { out.push(v); for o in v["children"].as_array().into_iter().flatten() { everything(o, out) } }
    lsblk["blockdevices"].as_array().into_iter().flatten().filter_map(|d| {
        if text(d, "type") != "disk" || !["usb", "mmc"].contains(&text(d, "tran")) || d["rm"].as_bool() != Some(true) || d["ro"].as_bool() == Some(true) || number(d, "size") < need.max(1) { return None }
        let mut parts = vec![]; everything(d, &mut parts);
        if !parts.iter().all(|v| ordinary(v)) { return None }
        let names: Vec<&str> = parts.iter().map(|v| text(v, "label")).filter(|n| !n.is_empty()).collect();
        Some(json!({ "id": text(d, "path"), "label": text(d, "model"), "extent": number(d, "size"), "names": names, "fingerprint": fingerprint(d) }))
    }).collect()
}

/// Fingerprint to check before writing that the disk and partitions are unchanged
fn fingerprint(d: &Value) -> String { format!("{}|{}|{}|{}|{}", number(d, "size"), text(d, "serial"), text(d, "wwn"), text(d, "ptuuid"), on_disk(d).len()) }

/// Asked from a running system: the disks will not be mounted after the restart,
/// and a disk without partitions was not read, so it must not be called empty
pub fn before_restart(lsblk: &mut Value) {
    fn unmount(v: &mut Value) {
        v["mountpoints"] = json!([]);
        for o in v["children"].as_array_mut().into_iter().flatten() { unmount(o) }
    }
    for d in lsblk["blockdevices"].as_array_mut().into_iter().flatten() {
        unmount(d);
        if d["children"].as_array().is_none_or(|c| c.is_empty()) { d["unknown"] = true.into() }
    }
}

pub fn all_items(lsblk: &Value, uefi: bool) -> Vec<Value> { lsblk["blockdevices"].as_array().map(|v| v.iter().filter_map(|d| description(d, uefi)).collect()).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;
    fn disk(add: Value) -> Value {
        let mut d = json!({"name": "nvme0n1", "path": "/dev/nvme0n1", "type": "disk", "size": 500 * GIB, "model": "Disk", "tran": "nvme", "rm": false, "pttype": "gpt", "mountpoints": [null]});
        for (k, v) in add.as_object().unwrap() { d[k] = v.clone() }
        d
    }
    fn partition(c: u64, from_gib: u64, gib: u64, fs: &str, typ: &str) -> Value {
        json!({"name": format!("nvme0n1p{c}"), "path": format!("/dev/nvme0n1p{c}"), "type": "part", "start": from_gib * GIB / 512 + if from_gib == 0 { 2048 } else { 0 }, "size": gib * GIB, "fstype": fs, "parttype": typ, "mountpoints": [null]})
    }
    fn windows(end: u64, fs: &str) -> Value { disk(json!({"children": [partition(1, 0, 1, "vfat", ESP), partition(2, 2, end - 2, fs, "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7")]})) }

    #[test]
    fn blank_drive_can_be_whole() {
        let p = description(&disk(json!({})), true).unwrap();
        assert_eq!((p["entire"].as_str(), p["vacant"].as_str(), p["blank"].as_bool()), (Some(""), Some("blank"), Some(true)));
    }
    #[test]
    fn full_windows_rejects_vacant_space() {
        let p = description(&windows(499, "ntfs"), true).unwrap();
        assert_eq!((p["windows"].as_bool(), p["vacant"].as_str()), (Some(true), Some("low-spots")));
    }
    #[test]
    fn freed_space_beside_windows() {
        let d = windows(300, "BitLocker");
        let p = description(&d, true).unwrap();
        assert_eq!((p["bitlocker"].as_bool(), p["vacant"].as_str()), (Some(true), Some("")));
        let (od, how_many) = is_vacant(&d);
        assert_eq!(od, 300 * GIB);
        assert!(od + how_many < 500 * GIB && how_many > 199 * GIB);
    }
    #[test]
    fn flash_drives_are_hidden() {
        assert!(description(&disk(json!({"tran": "usb"})), true).is_none());
        assert!(description(&disk(json!({"rm": true})), true).is_none());
        assert!(description(&disk(json!({"label": "LEVEN", "fstype": "iso9660"})), true).is_none());
        assert!(description(&disk(json!({"name": "zram0"})), true).is_none());
    }
    #[test]
    fn only_removable_drives_out_of_use_are_sticks() {
        let stick = |add: Value| { let mut d = disk(json!({"name": "sdb", "path": "/dev/sdb", "tran": "usb", "rm": true, "size": 16 * GIB, "children": [{"type": "part", "label": "PHOTOS", "mountpoints": ["/run/media/jana/PHOTOS"]}]})); for (k, v) in add.as_object().unwrap() { d[k] = v.clone() } sticks(&json!({"blockdevices": [d]}), 4 * GIB) };
        let s = stick(json!({}));
        assert_eq!((s.len(), s[0]["names"][0].as_str()), (1, Some("PHOTOS")));
        for wrong in [json!({"rm": false}), json!({"tran": "nvme"}), json!({"tran": "sata"}), json!({"ro": true}), json!({"size": 2 * GIB}), json!({"mountpoints": ["/"]}), json!({"mountpoints": ["[SWAP]"]}),
            json!({"children": [{"type": "part", "children": [{"type": "crypt", "mountpoints": ["/home"]}]}]}), json!({"children": [{"type": "part", "mountpoints": ["/run/initramfs/live"]}]})] {
            assert!(stick(wrong.clone()).is_empty(), "{wrong}");
        }
    }
    #[test]
    fn reject_unsupported() {
        assert_eq!(description(&disk(json!({})), false).unwrap()["entire"], "bios");
        assert_eq!(description(&disk(json!({"size": 30 * GIB})), true).unwrap()["entire"], "too-small");
        assert_eq!(description(&disk(json!({"mountpoints": ["/mnt"]})), true).unwrap()["entire"], "inUse-se");
        assert_eq!(description(&disk(json!({"fstype": "isw_raid_member"})), true).unwrap()["entire"], "group");
        for (k, v) in [("fstype", "LVM2_member"), ("fstype", "zfs_member"), ("parttype", "e75caf8f-f680-4cee-afa3-b001e56efc2d")] {
            let mut d = windows(300, "ntfs"); d["children"][1][k] = json!(v);
            assert_eq!(description(&d, true).unwrap()["entire"], "group", "{v}");
        }
        assert_eq!(description(&disk(json!({"unknown": true})), true).unwrap()["blank"], false);
        let mut d = windows(300, "ntfs"); d["pttype"] = json!("dos");
        assert_eq!(description(&d, true).unwrap()["vacant"], "former-table");
        let mut d = windows(300, "ext4"); d["children"][1]["fstype"] = json!("ext4");
        assert_eq!(description(&d, true).unwrap()["vacant"], "differs-linux");
        let mut d = windows(300, "ntfs"); d["children"][1]["mountpoints"] = json!(["/media/x"]);
        assert_eq!(description(&d, true).unwrap()["vacant"], "inUse-se");
    }
    #[test]
    fn can_resume_after_power_failure() {
        let mut d = windows(300, "ntfs");
        let mut n = partition(3, 300, 199, "btrfs", ""); n["partlabel"] = json!(UNFINISHED_LABEL);
        d["children"].as_array_mut().unwrap().push(n);
        assert_eq!(description(&d, true).unwrap()["vacant"], "");
        assert_eq!(is_vacant(&d).0, 300 * GIB);
        // A finished install is an ordinary Linux and is not touched
        d["children"][2]["partlabel"] = json!("leven-system");
        assert_eq!(description(&d, true).unwrap()["vacant"], "differs-linux");
    }
    #[test]
    fn running_system_does_not_count_as_in_use() {
        let mut d = windows(300, "ntfs"); d["children"][1]["mountpoints"] = json!(["C:"]);
        let mut all = json!({"blockdevices": [d, disk(json!({}))]});
        assert_eq!(all_items(&all, true)[0]["entire"], "inUse-se");
        before_restart(&mut all);
        let p = all_items(&all, true);
        assert_eq!((p[0]["entire"].as_str(), p[0]["vacant"].as_str(), p[1]["blank"].as_bool()), (Some(""), Some(""), Some(false)));
    }
    #[test]
    fn free_never_overlaps_partition() {
        let d = disk(json!({"children": [partition(3, 400, 99, "ntfs", ""), partition(1, 0, 1, "vfat", ESP), partition(2, 2, 98, "ntfs", "")]}));
        assert_eq!(is_vacant(&d), (100 * GIB, 300 * GIB));
    }
}
