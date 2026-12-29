// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! The install: partitions, copy of the running system, bootloader written last
use crate::drives;
use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type R<T> = Result<T, String>;
const GOAL: &str = "/run/leven-installer/goal";
const M: &str = "/run/leven-installer/system";
/// First line of our config on the boot partition, followed by the target partition UUID
const MARKER: &str = "# leven ";
const VOLUMES: [(&str, &str); 6] = [("@home", "/home"), ("@root", "/root"), ("@local", "/usr/local"), ("@log", "/var/log"), ("@cache", "/var/cache"), ("@flatpak", "/var/lib/flatpak")];

pub struct Assignment { pub disk: String, pub fingerprint: String, pub entire: bool, pub name: String, pub account: String, pub secret: String, pub computer: String, pub language: String, pub keyboard: Vec<String>, pub timezone: String }

impl Assignment {
    /// Nothing gets into a command before it passes here
    pub fn read(v: &Value) -> R<Self> {
        let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let z = Assignment { disk: t("disk"), fingerprint: t("fingerprint"), entire: t("method") == "entire", name: t("name"), account: t("account"), secret: t("secret"), computer: t("computer"), language: t("language"), keyboard: v["keyboard"].as_array().map(|p| p.iter().map(|k| k.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default(), timezone: t("timezone") };
        if !["entire", "vacant"].contains(&t("method").as_str()) { return Err("assignment-method".into()) }
        if !account_valid(&z.account) { return Err("assignment-account".into()) }
        if z.name.contains([':', ',', '\n', '=']) || z.name.chars().any(char::is_control) || z.name.trim().is_empty() { return Err("assignment-name".into()) }
        if z.secret.is_empty() || z.secret.contains(['\n', '\0']) { return Err("assignment-secret".into()) }
        let word = |s: &str, extra: &str| !s.is_empty() && s.len() < 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
        if !word(&z.computer, "-") || z.computer.starts_with('-') { return Err("assignment-computer".into()) }
        if !word(&z.language, "_.-") || !(1..=4).contains(&z.keyboard.len()) || !z.keyboard.iter().all(|k| { let (r, v) = arrangement(k); word(r, "_-") && (v.is_empty() || word(v, "_-")) }) { return Err("assignment-language".into()) }
        if !word(&z.timezone, "/_+-") || z.timezone.starts_with('/') || !Path::new("/usr/share/zoneinfo").join(&z.timezone).is_file() { return Err("assignment-timezone".into()) }
        Ok(z)
    }
}
fn arrangement(k: &str) -> (&str, &str) { k.strip_suffix(')').and_then(|k| k.split_once('(')).unwrap_or((k, "")) }
/// Keyboard file for login screen and new account; with a shortcut to switch layouts
fn keyboard(k: &[String]) -> String {
    let (r, v): (Vec<_>, Vec<_>) = k.iter().map(|k| arrangement(k)).unzip();
    format!("XKBMODEL=\"pc105\"\nXKBLAYOUT=\"{}\"\nXKBVARIANT=\"{}\"\nXKBOPTIONS=\"{}\"\nBACKSPACE=\"guess\"\n", r.join(","), v.join(","), if k.len() > 1 { "grp:alt_shift_toggle" } else { "" })
}
pub fn account_valid(u: &str) -> bool {
    u.len() <= 31 && u.starts_with(|c: char| c.is_ascii_lowercase()) && u.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !["/etc/passwd", "/etc/group"].iter().any(|s| taken(&fs::read_to_string(s).unwrap_or_default(), u))
}

/// Name used by the system (user or group only), or account creation fails after disk erase
fn taken(list: &str, u: &str) -> bool {
    list.lines().any(|r| r.split(':').next() == Some(u) && r.split(':').nth(2).and_then(|c| c.parse::<u32>().ok()).is_some_and(|c| !(1000..60000).contains(&c)))
}

fn launch(program: &str, co: &[&str]) -> R<String> { launch_with(program, co, None) }
fn launch_with(program: &str, co: &[&str], input: Option<&str>) -> R<String> {
    let mut p = Command::new(program).args(co).env("LC_ALL", "C.UTF-8").stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{program}: {e}"))?;
    if let Some(v) = input { p.stdin.take().unwrap().write_all(v.as_bytes()).map_err(|e| format!("{program}: {e}"))? }
    let o = p.wait_with_output().map_err(|e| format!("{program}: {e}"))?;
    let error = String::from_utf8_lossy(&o.stderr);
    // Arguments are not logged, they could reveal a password
    if !o.status.success() { return Err(format!("{program} {}: {}", co.first().unwrap_or(&""), error.trim())) }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
fn write(path: impl AsRef<Path>, co: &str) -> R<()> {
    let c = path.as_ref();
    if let Some(s) = c.parent() { fs::create_dir_all(s).map_err(|e| format!("{}: {e}", s.display()))? }
    fs::write(c, co).map_err(|e| format!("{}: {e}", c.display()))
}
pub fn lsblk() -> R<Value> {
    let t = launch("lsblk", &["-J", "-b", "-o", "NAME,PATH,TYPE,SIZE,MODEL,TRAN,RM,RO,PTTYPE,FSTYPE,LABEL,PARTTYPE,START,MOUNTPOINTS,UUID,LOG-SEC,PARTLABEL,SERIAL,WWN,PTUUID"])?;
    let mut v: Value = serde_json::from_str(&t).map_err(|e| format!("lsblk: {e}"))?;
    for d in v["blockdevices"].as_array_mut().into_iter().flatten() { supplement(d) }
    Ok(v)
}
/// What lsblk misses: card in a reader is not removable, "no partitions" is not "empty"
fn supplement(d: &mut Value) {
    let (name, path) = (d["name"].as_str().unwrap_or("").to_string(), d["path"].as_str().unwrap_or("").to_string());
    if name.starts_with("mmcblk") && fs::read_to_string(format!("/sys/block/{name}/device/type")).unwrap_or_default().trim() == "SD" { d["rm"] = true.into() }
    if d["type"] == "disk" && d["children"].is_null() && d["fstype"].is_null() { d["unknown"] = (!is_zeroed(&path, d["size"].as_u64().unwrap_or(0))).into() }
}
/// Checks the start and 16 spots; a headerless encrypted disk looks like random data
fn is_zeroed(path: &str, extent: u64) -> bool {
    use std::io::{Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(path) else { return false };
    let mut b = vec![0u8; 1 << 20];
    (0..17u64).all(|i| f.seek(SeekFrom::Start(extent / 17 * i / 4096 * 4096)).is_ok() && f.read_exact(&mut b).is_ok() && b.iter().all(|x| *x == 0))
}
fn find<'a>(v: &'a Value, path: &str) -> R<&'a Value> { v["blockdevices"].as_array().and_then(|d| d.iter().find(|x| x["path"] == path)).ok_or_else(|| "disk-vanished".into()) }
fn uuid(partition: &str) -> R<String> {
    let u = launch("blkid", &["-c", "/dev/null", "-s", "UUID", "-o", "value", partition])?.trim().to_string();
    if u.is_empty() { Err(format!("{partition} has no identifier")) } else { Ok(u) }
}
fn number(partition: &str) -> String { let z: Vec<char> = partition.chars().rev().take_while(char::is_ascii_digit).collect(); z.into_iter().rev().collect() }
pub fn uefi() -> bool { Path::new("/sys/firmware/efi/efivars").is_dir() }

/// Sizes the content, then pipes it through tar with progress
fn pour(origin: &str, destination: &str, skip: &[&str], announce: &mut dyn FnMut(f64)) -> R<()> {
    let for_du: Vec<String> = skip.iter().map(|v| format!("--exclude={origin}{}", v.trim_start_matches('.'))).collect();
    let mut du = vec!["-sxB1", "--apparent-size"];
    du.extend(for_du.iter().map(String::as_str));
    du.push(origin);
    let total: f64 = launch("du", &du)?.split_whitespace().next().and_then(|c| c.parse().ok()).unwrap_or(1.0f64).max(1.0);
    let excludes: Vec<String> = skip.iter().map(|v| format!("--exclude={v}")).collect();
    let mut z = Command::new("tar").args(["-C", origin, "--one-file-system", "--xattrs", "--xattrs-include=*", "--acls", "--numeric-owner", "-cf", "-"]).args(&excludes).arg(".").stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut d = Command::new("tar").args(["-C", destination, "--xattrs", "--xattrs-include=*", "--acls", "--numeric-owner", "-xpf", "-"]).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    // Read warnings right away, a full pipe would stall both programs
    let mut warnings = d.stderr.take().unwrap();
    let warnings = std::thread::spawn(move || { let mut t = Vec::new(); let _ = warnings.read_to_end(&mut t); String::from_utf8_lossy(&t).into_owned() });
    let (mut reader, mut writer) = (z.stdout.take().unwrap(), d.stdin.take().unwrap());
    let (mut piece, mut done, mut rec) = (vec![0u8; 1 << 20], 0f64, 0f64);
    loop {
        let n = reader.read(&mut piece).map_err(|e| format!("read: {e}"))?;
        if n == 0 { break }
        if writer.write_all(&piece[..n]).is_err() { break }
        done += n as f64;
        if done / total - rec > 0.01 { rec = done / total; announce(rec.min(1.0)) }
    }
    drop(writer); drop(reader);
    let ok = d.wait().map_err(|e| e.to_string())?.success();
    let warnings = warnings.join().unwrap_or_default();
    if !ok { return Err(format!("kopie: {}", warnings.lines().last().unwrap_or(""))) }
    if !z.wait().map_err(|e| e.to_string())?.success() { return Err("copy: reading the system".into()) }
    Ok(())
}

/// Read-only check of the Windows boot partition: no foreign Linux and enough space
fn inspect_efi(efi: &str, everything: &Value) -> R<()> {
    let m = "/run/leven-installer/efi";
    fs::create_dir_all(m).map_err(|e| e.to_string())?;
    launch("mount", &["-t", "vfat", "-o", "ro", efi, m])?;
    // Our file from an interrupted install is fine if it points to nothing finished
    let cfg = fs::read_to_string(format!("{m}/EFI/ubuntu/grub.cfg")).unwrap_or_default();
    let differs = Path::new(m).join("EFI/ubuntu").exists() && !cfg.strip_prefix(MARKER).and_then(|z| z.lines().next()).is_some_and(|u| !drives::done_partition(everything, u.trim()));
    let is_vacant = launch("df", &["-B1", "--output=avail", m]).ok().and_then(|t| t.lines().last().and_then(|r| r.trim().parse::<u64>().ok())).unwrap_or(0);
    launch("umount", &[m])?;
    if differs { return Err("disk-differs-linux".into()) }
    if is_vacant < 8 << 20 { return Err("disk-low-spots-start".into()) }
    Ok(())
}

/// Creates partitions, returns (efi, boot, system, whether efi is new)
fn partitions(z: &Assignment, newer: &mut Vec<String>) -> R<(String, String, String, bool)> {
    let pred = lsblk()?; let d = find(&pred, &z.disk)?;
    // Again from fresh output: the disk may have been swapped or mounted since selection
    let p = drives::description(d, uefi()).ok_or("disk-unknown")?;
    // /dev/sda may be a different disk after replugging
    if z.fingerprint.is_empty() || p["fingerprint"] != z.fingerprint.as_str() { return Err("disk-changed-se".into()) }
    let reason = p[if z.entire { "entire" } else { "vacant" }].as_str().unwrap_or("unknown_ones").to_string();
    if !reason.is_empty() { return Err(format!("disk-{reason}")) }
    let paths = |v: &Value| -> Vec<String> { v["children"].as_array().map(|c| c.iter().filter_map(|o| o["path"].as_str().map(String::from)).collect()).unwrap_or_default() };
    if z.entire {
        for o in paths(d) { launch("blockdev", &["--setrw", &o])?; launch("wipefs",&["-a", "-q", &o])?; }
        launch("wipefs", &["-a", "-q", &z.disk])?;
        launch_with("sfdisk", &["-q", "--wipe", "always", "--wipe-partitions", "always", &z.disk], Some("label: gpt\nsize=512M, type=U\nsize=2G, type=L\ntype=L\n"))?;
    } else {
        inspect_efi(&drives::esp(d).ok_or("disk-without-bootloader")?, &pred)?;
        let (od, how_many) = drives::is_vacant(d);
        // sfdisk counts in disk sectors, which are 4096 bytes on some disks
        let sector = d["log-sec"].as_u64().filter(|s| [512, 4096].contains(s)).ok_or("disk-sectors")?;
        for o in d["children"].as_array().into_iter().flatten().filter(|o| drives::is_unfinished(o)) { launch("sfdisk", &["-q", "--delete", "--no-reread", &z.disk, &number(o["path"].as_str().unwrap_or(""))])?; }
        let (s, k) = (od / sector, how_many / sector);
        let start = 2 * drives::GIB / sector;
        launch_with("sfdisk", &["-q", "--append", "--no-reread", "--wipe-partitions", "always", &z.disk], Some(&format!("start={s}, size={start}, type=L, name={n}\nstart={}, size={}, type=L, name={n}\n", s + start, k - start, n = drives::UNFINISHED_LABEL)))?;
    }
    let _ = launch("partprobe", &[&z.disk]).or_else(|_| launch("blockdev", &["--rereadpt", &z.disk])); launch("udevadm", &["settle", "-t", "15"])?;
    let po = lsblk()?; let d2 = find(&po, &z.disk)?; let prior = if z.entire { vec![] } else { d["children"].as_array().into_iter().flatten().filter(|o| !drives::is_unfinished(o)).filter_map(|o| o["path"].as_str().map(String::from)).collect() };
    if !z.entire {
        // Before formatting: check the new partitions lie only in the space that was free
        let (od, how_many) = drives::is_vacant(d);
        for o in d2["children"].as_array().into_iter().flatten().filter(|o| !prior.iter().any(|s| o["path"] == s.as_str())) {
            let start_at = o["start"].as_u64().unwrap_or(0) * 512;
            let end = start_at + o["size"].as_u64().unwrap_or(u64::MAX / 2);
            if start_at < od || end > od + how_many { return Err("partitions-spot".into()) }
        }
    }
    let mut c: Vec<(u64, String)> = d2["children"].as_array().map(|v| v.iter().filter_map(|o| Some((o["start"].as_u64()?, o["path"].as_str()?.to_string()))).filter(|(_, p)| !prior.contains(p)).collect()).unwrap_or_default();
    c.sort(); let c: Vec<String> = c.into_iter().map(|x| x.1).collect();
    for o in &c { launch("blockdev", &["--setrw", o])?; }
    if z.entire { if c.len() != 3 { return Err("partitions-count".into()) } Ok((c[0].clone(), c[1].clone(), c[2].clone(), true)) }
    else { *newer = c.clone(); if c.len() != 2 { return Err("partitions-count".into()) } Ok((drives::esp(d).ok_or("disk-without-bootloader")?, c[0].clone(), c[1].clone(), false)) }
}

pub fn install(z: &Assignment, sourceRef: &str, announce: &mut dyn FnMut(f64, &str)) -> R<()> {
    let mut newer = vec![];
    // The live system write-locks all disks, unlock only the chosen one
    write(GOAL, z.disk.trim_start_matches("/dev/"))?;
    let v = launch("blockdev", &["--setrw", &z.disk]).and_then(|_| work(z, sourceRef, &mut newer, announce));
    let _ = Command::new("umount").args(["-R", M]).stderr(Stdio::null()).status();
    if v.is_err() && !newer.is_empty() {
        for o in &newer { let _ = launch("sfdisk", &["-q", "--delete", "--no-reread", &z.disk, &number(o)]); }
    }
    let _ = launch("sync", &[]); let _ = launch("blockdev", &["--setro", &z.disk]); let _ = fs::remove_file(GOAL);
    v
}

fn work(z: &Assignment, sourceRef: &str, newer: &mut Vec<String>, announce: &mut dyn FnMut(f64, &str)) -> R<()> {
    announce(0.01, "disk");
    let (efi, start, system, is_new_efi) = partitions(z, newer)?;
    // Even on another disk: clock and boot menu are for the whole computer
    let windows = drives::all_items(&lsblk()?, uefi()).iter().any(|d| d["windows"] == true);
    if is_new_efi { launch("mkfs.vfat", &["-F", "32", "-n", "SYSTEM", &efi])?; } else { launch("blockdev", &["--setrw", &efi])?; }
    launch("mkfs.ext4", &["-q", "-F", "-L", "START", &start])?; launch("mkfs.btrfs", &["-q", "-f", "-L", "SYSTEM", &system])?;
    fs::create_dir_all(M).map_err(|e| e.to_string())?;
    launch("mount", &["-o", "compress=zstd:1,noatime", &system, M])?;
    fs::create_dir_all(format!("{M}/version")).map_err(|e| e.to_string())?;
    launch("btrfs", &["subvolume", "create", &format!("{M}/version/1")])?;
    for (s, _) in VOLUMES { launch("btrfs", &["subvolume", "create", &format!("{M}/{s}")])?; }
    let t = format!("{M}/version/1");
    announce(0.04, "duplicate");
    // Empty folders must stay, volumes are mounted into them
    pour(sourceRef, &t, &["./var/lib/flatpak/*", "./var/cache/*", "./var/log/*", "./home/*", "./root/*", "./usr/local/*", "./proc/*", "./sys/*", "./dev/*", "./run/*", "./tmp/*"], &mut |p| announce(0.04 + 0.4 * p, "duplicate"))?;
    for (s, kde) in [("@log", "/var/log"), ("@root", "/root"), ("@local", "/usr/local")] { pour(&format!("{sourceRef}{kde}"), &format!("{M}/{s}"), &[], &mut |_| ())?; }
    fs::create_dir_all(format!("{M}/@cache/apt/archives/partial")).map_err(|e| e.to_string())?;
    if Path::new(&format!("{sourceRef}/var/lib/flatpak")).is_dir() { pour(&format!("{sourceRef}/var/lib/flatpak"), &format!("{M}/@flatpak"), &[], &mut |p| announce(0.45 + 0.3 * p, "app"))?; }

    announce(0.76, "settings");
    let (us, uz, ue) = (uuid(&system)?, uuid(&start)?, uuid(&efi)?);
    // The bootloader says which system version to mount, so root is not listed
    let mut fstab: String = VOLUMES.iter().map(|(s, kde)| format!("UUID={us} {kde} btrfs subvol={s},noatime,compress=zstd:1 0 0\n")).collect();
    fstab += &format!("UUID={uz} /boot/version ext4 noatime 0 2\nUUID={ue} /boot/efi vfat umask=0077,nofail 0 2\n");
    write(format!("{t}/etc/fstab"), &fstab)?;
    for (s, kde) in VOLUMES { launch("mount", &["-o", &format!("subvol={s}"), &system, &format!("{t}{kde}")])?; }
    for s in ["boot/version", "boot/efi", "proc", "sys", "dev", "run", "tmp"] { fs::create_dir_all(format!("{t}/{s}")).map_err(|e| e.to_string())? }
    launch("mount", &[&start, &format!("{t}/boot/version")])?;
    for (kind, kde) in [("proc", "proc"), ("sysfs", "sys"), ("tmpfs", "run"), ("tmpfs", "tmp")] { launch("mount", &["-t", kind, kind, &format!("{t}/{kde}")])?; }
    launch("mount", &["--rbind", "/dev", &format!("{t}/dev")])?; launch("mount", &["--make-rslave", &format!("{t}/dev")])?;

    write(format!("{t}/etc/hostname"), &format!("{}\n", z.computer))?;
    write(format!("{t}/etc/hosts"), &format!("127.0.0.1 localhost\n127.0.1.1 {}\n::1 localhost\n", z.computer))?;
    write(format!("{t}/etc/locale.conf"), &format!("LANG={}\n", z.language))?;
    write(format!("{t}/etc/default/keyboard"), &keyboard(&z.keyboard))?;
    // Empty machine-id, systemd generates it on first boot
    write(format!("{t}/etc/machine-id"), "")?;
    // Windows keeps the hardware clock in local time, we adapt
    write(format!("{t}/etc/adjtime"), &format!("0.0 0 0\n0\n{}\n", if windows { "LOCAL" } else { "UTC" }))?;
    let v = |co: &[&str], input: Option<&str>| { let mut a = vec![t.as_str(), "/usr/bin/env", "PATH=/usr/sbin:/usr/bin:/sbin:/bin", "LC_ALL=C.UTF-8"]; a.extend_from_slice(co); launch_with("chroot", &a, input) };
    v(&["ln", "-sfn", &format!("/usr/share/zoneinfo/{}", z.timezone), "/etc/localtime"], None)?;
    let _ = v(&["userdel", "leven"], None); let _ = v(&["groupdel", "leven"], None);
    let _ = v(&["systemctl", "disable", "leven-record.service"], None);
    // Remove the installer too; the image build adds the bootloader to its folder
    let _ = v(&["dpkg", "--purge", "leven-installer"], None);
    for f in ["bootloader/shimx64.efi", "bootloader/mmx64.efi", "bootloader/grubx64.efi"] { let _ = fs::remove_file(format!("{t}/usr/lib/leven-installer/{f}")); }
    for s in ["/bootloader", ""] { let _ = fs::remove_dir(format!("{t}/usr/lib/leven-installer{s}")); }
    v(&["useradd", "-m", "-s", "/bin/bash", "-c", z.name.trim(), "-G", "sudo,video,render,audio", &z.account], None)?;
    v(&["chpasswd"], Some(&format!("{}:{}\n", z.account, z.secret)))?;

    announce(0.80, "bootloader");
    let mut kernels: Vec<PathBuf> = fs::read_dir(format!("{t}/boot")).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("vmlinuz-")) && p.is_file() && !p.is_symlink()).collect();
    kernels.sort(); let core = kernels.pop().ok_or("no kernel in the system")?;
    let version = core.file_name().unwrap().to_string_lossy().trim_start_matches("vmlinuz-").to_string();
    let initrd = format!("/boot/initrd.img-{version}");
    v(&["dracut", "--force", "--no-hostonly", "--add", "btrfs", "--omit", "nfs iscsi multipath lvm mdraid", "--zstd", &initrd, &version], None)?;
    announce(0.93, "bootloader");
    let b = format!("{t}/boot/version");
    for s in ["1", "grub"] { fs::create_dir_all(format!("{b}/{s}")).map_err(|e| e.to_string())? }
    for (a, c) in [(core.clone(), format!("{b}/1/vmlinuz")), (PathBuf::from(format!("{t}{initrd}")), format!("{b}/1/initrd"))] {
        let n = fs::copy(&a, &c).map_err(|e| format!("{c}: {e}"))?; if n < 1 << 20 { return Err(format!("{c} is suspiciously small")) }
    }
    write(format!("{b}/1/label"), "First version\n")?;
    fs::copy(format!("{t}/usr/share/leven-updates/grub.cfg"), format!("{b}/grub/grub.cfg")).map_err(|e| format!("grub.cfg: {e}"))?;
    let (m, c) = (format!("{t}/usr/share/leven-updates/theme"), format!("{b}/grub/theme"));
    launch("cp", &["-rT", &m, &c])?;
    let env = format!("{b}/grub/grubenv"); launch("grub-editenv", &[&env, "create"])?; launch("grub-editenv", &[&env, "set", "good=1", "latest=1"])?;
    if windows { launch("grub-editenv", &[&env, "set", "following=1"])?; }
    write(format!("{b}/grub/version.cfg"), &entry(&us))?;

    launch("sync", &[])?;
    let e = format!("{t}/boot/efi"); launch("mount", &["-t", "vfat", &efi, &e])?;
    let v = bootloader(&e, &uz, is_new_efi).and_then(|_| complete(z, &efi, &start, &system, is_new_efi, announce));
    if v.is_err() && !is_new_efi {
        // On the Windows partition remove only what we wrote, the folder only if empty
        for f in ["leven/shimx64.efi", "leven/mmx64.efi", "leven/grubx64.efi", "ubuntu/grub.cfg"] { let _ = fs::remove_file(format!("{e}/EFI/{f}")); }
        for s in ["leven", "ubuntu"] { let _ = fs::remove_dir(format!("{e}/EFI/{s}")); }
    }
    v?;
    // After the boot entry is written nothing is rolled back
    let _ = launch("sync", &[]);
    announce(1.0, "done");
    Ok(())
}

fn bootloader(e: &str, uz: &str, is_new_efi: bool) -> R<()> {
    let ours =format!("{e}/EFI/leven"); fs::create_dir_all(&ours).map_err(|x| x.to_string())?;
    let loader_dir = "/usr/lib/leven-installer/bootloader";
    for f in ["shimx64.efi", "mmx64.efi", "grubx64.efi"] { fs::copy(format!("{loader_dir}/{f}"), format!("{ours}/{f}")).map_err(|x| format!("{f}: {x}"))?; }
    // Ubuntu's signed GRUB looks for its config only here
    let cfg = format!("{MARKER}{uz}\nsearch --no-floppy --fs-uuid --set=root {uz}\nconfigfile ($root)/grub/grub.cfg\n");
    write(format!("{e}/EFI/ubuntu/grub.cfg"), &cfg)?;
    if is_new_efi {
        // Fallback boot path for firmware that forgets our entry; next to Windows it is theirs
        for (a, c) in [("shimx64.efi", "BOOTX64.EFI"), ("mmx64.efi", "mmx64.efi"), ("grubx64.efi", "grubx64.efi")] { fs::create_dir_all(format!("{e}/EFI/BOOT")).map_err(|x| x.to_string())?; fs::copy(format!("{loader_dir}/{a}"), format!("{e}/EFI/BOOT/{c}")).map_err(|x| x.to_string())?; }
    }
    launch("sync", &[]).map(|_| ())
}

/// Boot entry first, then partitions stop being unfinished
fn complete(z: &Assignment, efi: &str, start: &str, system: &str, is_new_efi: bool, announce: &mut dyn FnMut(f64, &str)) -> R<()> {
    announce(0.98, "start");
    let written = launch("efibootmgr", &["-q", "-c", "-d", &z.disk, "-p", &number(efi), "-L", "Leven", "-l", "\\EFI\\leven\\shimx64.efi"]);
    // A whole disk boots without the entry, next to Windows our system would not start
    if let Err(x) = written { if !is_new_efi { return Err(x) } eprintln!("boot entry was not written: {x}") }
    if !is_new_efi { for (o, n) in [(start, "leven-start"), (system, "leven-system")] { if let Err(x) = launch("sfdisk", &["-q", "--no-reread", "--part-label", &z.disk, &number(o), n]) { eprintln!("partition name: {x}") } } }
    Ok(())
}

/// Same format as written by entries() in updates/leven-version
fn entry(us: &str) -> String {
    format!("menuentry \"Leven\" --class leven --id v1 {{\n    linux /1/vmlinuz root=UUID={us} rootflags=subvol=version/1,noatime rw leven.version=1 rd.shell=0 rd.emergency=reboot panic=10 quiet splash loglevel=3 $extra\n    initrd /1/initrd\n}}\nset fallback=0\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn success() -> Value { json!({"disk": "/dev/x", "method": "entire", "name": "Jana Nováková", "account": "jana", "secret": "příliš: žluťoučký", "computer": "jana-pc", "language": "cs_CZ.UTF-8", "keyboard": ["cz(qwerty)", "us"], "timezone": "Europe/Prague"}) }
    #[test]
    fn good_request_passes() { assert!(Assignment::read(&success()).is_ok()) }
    #[test]
    fn bad_request_fails() {
        for (k, v) in [("account", "root"), ("account", "users"), ("account", "nobody"), ("account", "Jana"), ("account", "jana;reboot"), ("account", ""), ("name", "a:0:0"), ("name", " "), ("secret", "a\nroot:x"), ("secret", ""), ("computer", "-x"), ("computer", "a b"), ("language", "$(id)"), ("timezone", "../../etc/passwd"), ("timezone", "/etc/passwd"), ("method", "zmensit")] {
            let mut z = success(); z[k] = json!(v); assert!(Assignment::read(&z).is_err(), "{k}={v}");
        }
        for v in [json!("cz"), json!([]), json!(["cz\"; reboot"]), json!(["cz()", ""]), json!(["cz(a\nb)"]), json!(["cz", "us", "de", "sk", "pl"])] {
            let mut z = success(); z["keyboard"] = v.clone(); assert!(Assignment::read(&z).is_err(), "klavesnice={v}");
        }
    }
    #[test]
    fn keyboard_keeps_variants_with_layouts() {
        let s = keyboard(&["us".into(), "cz(qwerty)".into()]);
        assert!(s.contains("XKBLAYOUT=\"us,cz\"\nXKBVARIANT=\",qwerty\"\nXKBOPTIONS=\"grp:alt_shift_toggle\""));
        assert!(keyboard(&["cz".into()]).contains("XKBLAYOUT=\"cz\"\nXKBVARIANT=\"\"\nXKBOPTIONS=\"\""));
    }
}
