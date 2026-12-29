// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Writing the image to a flash drive and reading it back; which device it is and how it opens is up to the host
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};

/// What to write where; the fingerprint belongs to the drive the person saw
#[derive(Serialize, Deserialize, Clone)]
pub struct Job { pub id: String, pub fingerprint: String, pub image: String, pub sha256: String, pub size: u64 }

pub trait Device: Read + Write + Seek {
    fn flush_all(&mut self) -> std::io::Result<()>;
    /// What is read next must come from the drive, not from memory
    fn forget(&mut self) {}
}

const BLOCK: usize = 4 << 20;
/// The part firmware and systems look at first
const HEAD: u64 = BLOCK as u64;
/// Drives take only whole sectors
const SECTOR: usize = 4096;

/// Memory aligned to sectors, some drives refuse anything else
struct Buffer(Vec<u8>, usize);
impl Buffer {
    fn new() -> Self { let v = vec![0u8; BLOCK + SECTOR]; let o = v.as_ptr().align_offset(SECTOR); Buffer(v, o) }
    fn all(&mut self) -> &mut [u8] { &mut self.0[self.1..self.1 + BLOCK] }
}

fn fill(from: &mut impl Read, b: &mut [u8]) -> std::io::Result<()> { from.read_exact(b) }
fn whole(n: usize) -> usize { n.div_ceil(SECTOR) * SECTOR }

/// The beginning goes last: a drive pulled out halfway does not pretend to be finished.
/// `report` gets the step and bytes done, its error stops the writing
pub fn write(image: &mut (impl Read + Seek), device: &mut impl Device, extent: u64, job: &Job, report: &mut dyn FnMut(&str, u64) -> Result<(), String>) -> Result<(), String> {
    let (failed, unreadable) = (|_| "stick-write".to_string(), |_| "stick-image".to_string());
    if job.size == 0 || whole(job.size as usize) as u64 > extent { return Err("stick-small".into()) }
    let mut b = Buffer::new();
    report("write", 0)?;
    device.seek(SeekFrom::Start(0)).map_err(failed)?;
    device.write_all(&b.all()[..(HEAD.min(extent) as usize / SECTOR) * SECTOR]).map_err(failed)?;
    // A copy of the old partition table is kept at the very end
    let tail = extent / SECTOR as u64 * SECTOR as u64;
    if tail >= whole(job.size as usize) as u64 + (1 << 20) {
        device.seek(SeekFrom::Start(tail - (1 << 20))).map_err(failed)?;
        device.write_all(&b.all()[..1 << 20]).map_err(failed)?;
    }
    device.flush_all().map_err(failed)?;
    let starts = (1..job.size.div_ceil(HEAD)).chain([0]);
    for (done, i) in starts.enumerate() {
        let at = i * HEAD;
        let n = (job.size - at).min(HEAD) as usize;
        let b = b.all();
        b[n..].fill(0);
        image.seek(SeekFrom::Start(at)).and_then(|_| fill(image, &mut b[..n])).map_err(unreadable)?;
        device.seek(SeekFrom::Start(at)).and_then(|_| device.write_all(&b[..whole(n)])).map_err(failed)?;
        // Otherwise the bar would finish long before the drive does
        if done % 8 == 7 { device.flush_all().map_err(failed)? }
        report("write", ((done as u64 + 1) * HEAD).min(job.size))?;
    }
    device.flush_all().map_err(failed)?;
    device.forget();
    let mut hash = Sha256::new();
    device.seek(SeekFrom::Start(0)).map_err(failed)?;
    let mut at = 0;
    while at < job.size {
        let n = (job.size - at).min(HEAD) as usize;
        let b = b.all();
        fill(device, &mut b[..whole(n)]).map_err(|_| "stick-verify")?;
        hash.update(&b[..n]);
        at += n as u64;
        report("verify", at)?;
    }
    let sum: String = hash.finalize().iter().map(|x| format!("{x:02x}")).collect();
    if sum != job.sha256.to_ascii_lowercase() { return Err("stick-verify".into()) }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    struct Pretended { data: Cursor<Vec<u8>>, breaks: bool }
    impl Read for Pretended { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.data.read(b) } }
    impl Seek for Pretended { fn seek(&mut self, s: SeekFrom) -> std::io::Result<u64> { self.data.seek(s) } }
    impl Write for Pretended {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            assert!(b.len() % SECTOR == 0 && self.data.position() % SECTOR as u64 == 0 && b.as_ptr().align_offset(SECTOR) == 0);
            assert!(self.data.position() as usize + b.len() <= self.data.get_ref().len());
            self.data.write(b)
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    impl Device for Pretended {
        fn flush_all(&mut self) -> std::io::Result<()> { Ok(()) }
        fn forget(&mut self) { if self.breaks { self.data.get_mut()[5_000_000] ^= 1 } }
    }
    fn image(n: usize) -> (Vec<u8>, Job) {
        let v: Vec<u8> = (0..n).map(|i| (i * 31 % 251) as u8 + 1).collect();
        let sha256 = Sha256::digest(&v).iter().map(|x| format!("{x:02x}")).collect();
        (v, Job { id: String::new(), fingerprint: String::new(), image: String::new(), sha256, size: n as u64 })
    }
    fn stick(n: usize, breaks: bool) -> Pretended { Pretended { data: Cursor::new(vec![0xee; n]), breaks } }

    #[test]
    fn writes_all_and_clears_the_old_table() {
        for n in [2048, HEAD as usize, 3 * HEAD as usize + 2048] {
            let (v, job) = image(n);
            let mut s = stick(32 << 20, false);
            write(&mut Cursor::new(&v), &mut s, 32 << 20, &job, &mut |_, _| Ok(())).unwrap();
            let d = s.data.into_inner();
            assert!(d[..n] == v[..] && d[d.len() - (1 << 20)..].iter().all(|x| *x == 0));
        }
    }
    #[test]
    fn stopped_halfway_does_not_start() {
        let (v, job) = image(20 << 20);
        let mut s = stick(32 << 20, false);
        let e = write(&mut Cursor::new(&v), &mut s, 32 << 20, &job, &mut |_, n| if n > 10 << 20 { Err("stopped".into()) } else { Ok(()) });
        assert_eq!(e, Err("stopped".into()));
        assert!(s.data.get_ref()[..HEAD as usize].iter().all(|x| *x == 0));
    }
    #[test]
    fn bad_or_small_drive_is_told() {
        let (v, job) = image(8 << 20);
        assert_eq!(write(&mut Cursor::new(&v), &mut stick(32 << 20, true), 32 << 20, &job, &mut |_, _| Ok(())), Err("stick-verify".into()));
        let mut s = stick(4 << 20, false);
        assert_eq!(write(&mut Cursor::new(&v), &mut s, 4 << 20, &job, &mut |_, _| Ok(())), Err("stick-small".into()));
        assert!(s.data.get_ref().iter().all(|x| *x == 0xee));
        assert_eq!(write(&mut Cursor::new(&v[..100]), &mut stick(32 << 20, false), 32 << 20, &job, &mut |_, _| Ok(())), Err("stick-image".into()));
    }
}
