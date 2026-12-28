// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Facts about Windows in the shape of lsblk output. For questions disks are opened without any access
//! right, which cannot read or write their content. Only write-elevated opens one for writing.
use serde_json::{json, Value};
use std::ffi::c_void;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::{fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle}};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, PROPERTYKEY};
use windows::Win32::Storage::FileSystem::{BusTypeAta, BusTypeFileBackedVirtual, BusTypeMmc, BusTypeNvme, BusTypeSata, BusTypeSd, BusTypeSpaces, BusTypeUsb, CreateFileW, GetLogicalDrives, GetVolumeInformationW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::Storage::FileSystem::{FindFirstVolumeW, FindNextVolumeW, FindVolumeClose, FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_WRITE_THROUGH, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceProperty, DISK_GEOMETRY_EX, DRIVE_LAYOUT_INFORMATION_EX, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, IOCTL_DISK_GET_DRIVE_LAYOUT_EX, IOCTL_STORAGE_QUERY_PROPERTY, PARTITION_INFORMATION_EX, PARTITION_STYLE_GPT, PARTITION_STYLE_MBR,
    STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY, VOLUME_DISK_EXTENTS,
};
use windows::Win32::System::SystemInformation::{FirmwareTypeUefi, GetFirmwareType, FIRMWARE_TYPE};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;
const BITLOCKER: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x2d152b40_ca39_40db_b2cc_573725b2fec5), pid: 5 };

pub fn uefi() -> bool {
    let mut t = FIRMWARE_TYPE::default();
    unsafe { GetFirmwareType(&mut t) }.is_ok() && t == FirmwareTypeUefi
}
pub fn system() -> String { "Windows".into() }

struct Device(HANDLE);
impl Drop for Device { fn drop(&mut self) { let _ = unsafe { CloseHandle(self.0) }; } }
impl Device {
    fn open(path: &str) -> Option<Self> {
        let p: Vec<u16> = path.encode_utf16().chain([0]).collect();
        unsafe { CreateFileW(PCWSTR(p.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok().map(Device)
    }
    /// The answer is kept in u64 so that every structure in it is aligned
    fn ask(&self, code: u32, question: &[u8]) -> Option<Vec<u64>> {
        let mut b = vec![0u64; 8192];
        let mut n = 0;
        let input = (!question.is_empty()).then_some(question.as_ptr() as *const c_void);
        unsafe { DeviceIoControl(self.0, code, input, question.len() as u32, Some(b.as_mut_ptr() as *mut c_void), (b.len() * 8) as u32, Some(&mut n), None) }.ok()?;
        Some(b)
    }
}

fn guid(g: &GUID) -> String { format!("{g:?}").to_ascii_lowercase() }
fn wide(t: &[u16]) -> String { String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]) }

/// What Linux would find on the volume: an encrypted one is BitLocker, whatever Windows sees inside
fn filesystem(letter: char) -> Option<(String, String)> {
    let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain([0]).collect();
    let item: windows::core::Result<IShellItem2> = unsafe { SHCreateItemFromParsingName(PCWSTR(root.as_ptr()), None) };
    // 1 on, 2 off, 3 encrypting, 4 decrypting, 5 suspended, 6 locked, 8 waiting for its key
    if item.and_then(|i| unsafe { i.GetInt32(&BITLOCKER) }).is_ok_and(|s| ![0, 2].contains(&s)) { return Some(("BitLocker".into(), String::new())) }
    let (mut label, mut kind) = ([0u16; 261], [0u16; 261]);
    unsafe { GetVolumeInformationW(PCWSTR(root.as_ptr()), Some(&mut label), None, None, None, Some(&mut kind)) }.ok()?;
    let kind = match wide(&kind).as_str() { "NTFS" => "ntfs".into(), "FAT32" | "FAT" => "vfat".into(), k => k.to_ascii_lowercase() };
    Some((kind, wide(&label)))
}

/// Volumes with a letter: disk number, where they start, filesystem, label
fn volumes() -> Vec<(u32, i64, String, String)> {
    let present = unsafe { GetLogicalDrives() };
    let mut v = vec![];
    for letter in (0..26u8).filter(|i| present & (1 << i) != 0).map(|i| (b'A' + i) as char) {
        let Some(b) = Device::open(&format!(r"\\.\{letter}:")).and_then(|d| d.ask(IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[])) else { continue };
        let e = unsafe { &*(b.as_ptr() as *const VOLUME_DISK_EXTENTS) };
        let (kind, label) = filesystem(letter).unwrap_or_default();
        let n = (e.NumberOfDiskExtents as usize).min(64);
        for x in unsafe { std::slice::from_raw_parts(e.Extents.as_ptr(), n) } {
            // A volume over several places is a group of disks, same as in Linux
            v.push((x.DiskNumber, x.StartingOffset, if n > 1 { "windows_member".into() } else { kind.clone() }, label.clone()));
        }
    }
    v
}

fn disk(n: u32, volumes: &[(u32, i64, String, String)]) -> Option<Value> {
    let path = format!(r"\\.\PhysicalDrive{n}");
    let d = Device::open(&path)?;
    let g = d.ask(IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[])?;
    let size = unsafe { &*(g.as_ptr() as *const DISK_GEOMETRY_EX) }.DiskSize as u64;
    let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
    let q = unsafe { std::slice::from_raw_parts(&q as *const _ as *const u8, size_of_val(&q)) };
    let (mut model, mut bus, mut removable) = (String::new(), "", false);
    if let Some(b) = d.ask(IOCTL_STORAGE_QUERY_PROPERTY, q) {
        let s = unsafe { &*(b.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR) };
        // Not disks of the computer: a mounted image and a space made of several disks
        if [BusTypeFileBackedVirtual, BusTypeSpaces].contains(&s.BusType) { return None }
        let bytes = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, b.len() * 8) };
        let at = |o: u32| if o == 0 { String::new() } else { bytes.get(o as usize..).map(|t| String::from_utf8_lossy(t.split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string()).unwrap_or_default() };
        let (vendor, product) = (at(s.VendorIdOffset), at(s.ProductIdOffset));
        model = if vendor.is_empty() || product.starts_with(&vendor) { product } else { format!("{vendor} {product}") };
        bus = match s.BusType { t if t == BusTypeUsb => "usb", t if t == BusTypeNvme => "nvme", t if t == BusTypeSata || t == BusTypeAta => "sata", t if t == BusTypeSd || t == BusTypeMmc => "mmc", _ => "" };
        removable = s.RemovableMedia || s.BusType == BusTypeSd;
    }
    let mut v = json!({ "name": format!("PhysicalDrive{n}"), "path": path, "type": "disk", "size": size, "model": model, "tran": bus, "rm": removable });
    if let Some(b) = d.ask(IOCTL_DISK_GET_DRIVE_LAYOUT_EX, &[]) {
        let l = unsafe { &*(b.as_ptr() as *const DRIVE_LAYOUT_INFORMATION_EX) };
        let gpt = l.PartitionStyle == PARTITION_STYLE_GPT.0 as u32;
        if gpt || l.PartitionStyle == PARTITION_STYLE_MBR.0 as u32 {
            v["pttype"] = if gpt { "gpt" } else { "dos" }.into();
            let most = (b.len() * 8 - std::mem::offset_of!(DRIVE_LAYOUT_INFORMATION_EX, PartitionEntry)) / size_of::<PARTITION_INFORMATION_EX>();
            let all = unsafe { std::slice::from_raw_parts(l.PartitionEntry.as_ptr(), (l.PartitionCount as usize).min(most)) };
            let parts: Vec<Value> = all.iter().filter_map(|p| {
                let (kind, name) = if gpt {
                    let g = unsafe { p.Anonymous.Gpt };
                    if g.PartitionType == GUID::zeroed() { return None }
                    (guid(&g.PartitionType), wide(&{ g.Name }))
                } else {
                    let t = unsafe { p.Anonymous.Mbr.PartitionType };
                    if t == 0 { return None }
                    (format!("{t:#x}"), String::new())
                };
                let (_, _, fs, label) = volumes.iter().find(|v| v.0 == n && v.1 == p.StartingOffset).cloned().unwrap_or_default();
                Some(json!({ "type": "part", "path": format!("{n}-{}", p.PartitionNumber), "start": p.StartingOffset as u64 / 512, "size": p.PartitionLength as u64, "parttype": kind, "partlabel": name, "fstype": fs, "label": label }))
            }).collect();
            v["children"] = parts.into();
        }
    }
    Some(v)
}

pub fn disks() -> Result<Value, String> {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let volumes = volumes();
    let all: Vec<Value> = (0..64).filter_map(|n| disk(n, &volumes)).collect();
    if all.is_empty() { return Err("disks".into()) }
    Ok(json!({ "blockdevices": all }))
}

pub fn removable() -> Result<Value, String> { disks() }

const FSCTL_LOCK_VOLUME: u32 = 0x0009_0018;
const FSCTL_DISMOUNT_VOLUME: u32 = 0x0009_0020;
const IOCTL_DISK_DELETE_DRIVE_LAYOUT: u32 = 0x0007_C100;
const IOCTL_DISK_UPDATE_PROPERTIES: u32 = 0x0007_0140;
fn utf16(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

struct Drive(std::fs::File);
impl std::io::Read for Drive { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.0.read(b) } }
impl std::io::Write for Drive {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.0.write(b) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}
impl std::io::Seek for Drive { fn seek(&mut self, s: std::io::SeekFrom) -> std::io::Result<u64> { self.0.seek(s) } }
impl crate::stick::Device for Drive { fn flush_all(&mut self) -> std::io::Result<()> { self.0.sync_all() } }

/// Every volume, also one without a letter
fn all_volumes() -> Vec<String> {
    let mut name = [0u16; 260];
    let Ok(h) = (unsafe { FindFirstVolumeW(&mut name) }) else { return vec![] };
    let mut v = vec![];
    loop {
        v.push(wide(&name).trim_end_matches('\\').to_string());
        if unsafe { FindNextVolumeW(h, &mut name) }.is_err() { break }
    }
    let _ = unsafe { FindVolumeClose(h) };
    v
}

fn control(f: &std::fs::File, code: u32) -> bool {
    let mut n = 0;
    unsafe { DeviceIoControl(HANDLE(f.as_raw_handle()), code, None, 0, None, 0, Some(&mut n), None) }.is_ok()
}

fn put(job: &crate::stick::Job, report: &mut dyn FnMut(&str, u64) -> Result<(), String>) -> Result<(), String> {
    let mut image = std::fs::File::open(&job.image).map_err(|_| "stick-image")?;
    let drive = crate::chosen(job)?;
    let number: u32 = job.id.trim_start_matches(r"\\.\PhysicalDrive").parse().map_err(|_| "stick-gone")?;
    // Held until the end, so that nothing opens a file on them meanwhile
    let mut held = vec![];
    for path in all_volumes() {
        let Some(b) = Device::open(&path).and_then(|d| d.ask(IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[])) else { continue };
        let e = unsafe { &*(b.as_ptr() as *const VOLUME_DISK_EXTENTS) };
        let on = unsafe { std::slice::from_raw_parts(e.Extents.as_ptr(), (e.NumberOfDiskExtents as usize).min(64)) };
        if !on.iter().any(|x| x.DiskNumber == number) { continue }
        let f = std::fs::OpenOptions::new().read(true).write(true).open(&path).map_err(|_| "stick-inUse")?;
        // The Explorer looks into drives all the time, so more than one try
        if !(0..20).any(|_| control(&f, FSCTL_LOCK_VOLUME) || { std::thread::sleep(std::time::Duration::from_millis(250)); false }) { return Err("stick-inUse".into()) }
        if !control(&f, FSCTL_DISMOUNT_VOLUME) { return Err("stick-inUse".into()) }
        held.push(f);
    }
    let f = std::fs::OpenOptions::new().read(true).write(true).custom_flags(FILE_FLAG_WRITE_THROUGH.0).open(&job.id).map_err(|_| "stick-denied")?;
    // Without partitions Windows does not guard any part of the drive
    control(&f, IOCTL_DISK_DELETE_DRIVE_LAYOUT);
    let mut device = Drive(f);
    let r = crate::stick::write(&mut image, &mut device, drive["extent"].as_u64().unwrap_or(0), job, report);
    control(&device.0, IOCTL_DISK_UPDATE_PROPERTIES);
    drop(held);
    r
}

/// The part that runs as administrator: takes the one job from the pipe and tells into it how it goes
pub fn elevated(pipe: &str) {
    if !pipe.starts_with(r"\\.\pipe\leven-") { return }
    let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(pipe) else { return };
    let mut line = String::new();
    if BufReader::new(&f).read_line(&mut line).is_err() { return }
    let Ok(job) = serde_json::from_str(&line) else { return };
    let mut tell = |v: Value| writeln!(&f, "{v}").map_err(|_| "stopped".to_string());
    let r = put(&job, &mut crate::reporter(&mut tell));
    let _ = tell(match r { Ok(()) => json!({ "step": "written" }), Err(e) => json!({ "error": e }) });
    let _ = unsafe { FlushFileBuffers(HANDLE(f.as_raw_handle())) };
}

/// Windows asks for consent and starts this program once more as administrator. When this one ends,
/// the pipe breaks and the other stops writing
pub fn write(job: &crate::stick::Job) -> Result<(), String> {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = format!(r"\\.\pipe\leven-{}-{unique:x}", std::process::id());
    let h = unsafe { CreateNamedPipeW(PCWSTR(utf16(&name).as_ptr()), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 65536, 65536, 0, None) };
    if h.is_invalid() { return Err("stick-denied".into()) }
    let server = unsafe { std::fs::File::from_raw_handle(h.0) };
    let program = std::env::current_exe().map_err(|_| "stick-denied")?;
    let (verb, file, parameters) = (utf16("runas"), utf16(&program.to_string_lossy()), utf16(&format!("write-elevated {name}")));
    let mut info = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS, lpVerb: PCWSTR(verb.as_ptr()), lpFile: PCWSTR(file.as_ptr()), lpParameters: PCWSTR(parameters.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    unsafe { ShellExecuteExW(&mut info) }.map_err(|_| "stick-denied")?;
    // If the other one ends without coming, this takes its place at the pipe so that the waiting ends
    let process = info.hProcess.0 as usize;
    std::thread::spawn(move || {
        unsafe { WaitForSingleObject(HANDLE(process as *mut c_void), INFINITE) };
        let _ = std::fs::OpenOptions::new().read(true).write(true).open(&name);
    });
    // An error here also means that it is already connected
    let _ = unsafe { ConnectNamedPipe(h, None) };
    writeln!(&server, "{}", serde_json::to_string(job).map_err(|_| "job")?).map_err(|_| "stick-denied")?;
    for line in BufReader::new(&server).lines() {
        let Some(v) = line.ok().and_then(|l| serde_json::from_str::<Value>(&l).ok()) else { break };
        if let Some(e) = v["error"].as_str() { return Err(e.into()) }
        if v["step"] == "written" { return Ok(()) }
        crate::say(v)?;
    }
    Err("stick-write".into())
}
