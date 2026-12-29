// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Launcher helper, runs as an ordinary user: check lists disks, release verifies a download offer,
//! sticks lists flash drives and write puts the image on one of them
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "linux.rs")]
mod host;
mod release;
mod stick;
use leven_installer_rules::drives;
use serde_json::{json, Value};

/// Why the computer cannot be restarted straight into the installer; empty = it can.
/// Until a safe return to Windows and Linux is proven, nobody may fill in the empty one.
const RESTART: &str = "unproven";

fn check() -> Result<Value, String> {
    let mut disks = host::disks()?;
    drives::before_restart(&mut disks);
    let uefi = host::uefi();
    Ok(json!({ "system": host::system(), "uefi": uefi, "drives": drives::all_items(&disks, uefi), "restart": RESTART }))
}

/// Writing on Windows was never tried on a real one, so it needs a build made for that trial
const WRITES: bool = cfg!(not(windows)) || option_env!("LEVEN_WINDOWS_STICKS").is_some();

fn sticks(need: u64) -> Result<Vec<Value>, String> { Ok(drives::sticks(&host::removable()?, need)) }

/// Told line by line, nobody listening any more stops the writing
fn say(v: Value) -> Result<(), String> {
    use std::io::Write;
    let mut o = std::io::stdout().lock();
    writeln!(o, "{v}").and_then(|_| o.flush()).map_err(|_| "stopped".into())
}
fn reporter(mut to: impl FnMut(Value) -> Result<(), String>) -> impl FnMut(&str, u64) -> Result<(), String> {
    let mut last = (String::new(), std::time::Instant::now());
    move |step, done| {
        if last.0 == step && last.1.elapsed().as_millis() < 150 { return Ok(()) }
        last = (step.into(), std::time::Instant::now());
        to(json!({ "step": step, "done": done }))
    }
}

/// The drive is looked up again: another one could have got its name since the person chose
fn chosen(job: &stick::Job) -> Result<Value, String> {
    sticks(job.size)?.into_iter().find(|s| s["id"] == job.id.as_str() && s["fingerprint"] == job.fingerprint.as_str()).ok_or_else(|| "stick-gone".into())
}

fn write() -> Result<Value, String> {
    if !WRITES { return Err("unproven".into()) }
    let job: stick::Job = serde_json::from_reader(std::io::stdin().lock()).map_err(|_| "job")?;
    host::write(&job)?;
    Ok(json!({ "step": "written" }))
}

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        Some("check") => check(),
        Some("release") => release::from_input(std::io::stdin().lock()),
        Some("sticks") if WRITES => sticks(std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(1)).map(|s| json!({ "sticks": s })),
        Some("write") => write(),
        #[cfg(windows)]
        Some("write-elevated") if WRITES => { host::elevated(&std::env::args().nth(2).unwrap_or_default()); return }
        _ => { eprintln!("usage: check | release | sticks <bytes> | write"); std::process::exit(2) }
    };
    match result {
        Ok(v) => println!("{v}"),
        Err(e) => { println!("{}", json!({ "error": e })); std::process::exit(1) }
    }
}
