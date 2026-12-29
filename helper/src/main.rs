// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Installer helper, runs as root on the live system: disky lists, nainstaluj reads JSON
mod installation;
use leven_installer_rules::drives;
use serde_json::{json, Value};
use std::io::{Read, Write};

fn main() {
    let co = std::env::args().nth(1).unwrap_or_default();
    let is_live = std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|x| x == "leven.isLive=1");
    let result = match co.as_str() {
        "drives" => installation::lsblk().map(|v| println!("{}", json!({ "uefi": installation::uefi(), "drives": drives::all_items(&v, installation::uefi()) }))),
        "install" if !is_live => Err("missing-live".into()),
        "install" => {
            let mut t = String::new(); let _ = std::io::stdin().read_to_string(&mut t);
            serde_json::from_str::<Value>(&t).map_err(|_| "assignment".to_string()).and_then(|v| installation::Assignment::read(&v)).and_then(|z| {
                // Lock against running twice, released when the program exits
                let _ = std::fs::create_dir_all("/run/leven-installer");
                let lockscreen = std::fs::File::create("/run/leven-installer/lockscreen").map_err(|e| e.to_string())?;
                lockscreen.try_lock().map_err(|_| "already-running".to_string())?;
                // Sleep, lid close and power button must not interrupt the install
                let bdi = std::process::Command::new("systemd-inhibit").args(["--what=shutdown:sleep:idle:handle-lid-switch:handle-power-key", "--mode=block", "--who=Installation", "--why=Installing the system", "sleep", "infinity"]).spawn();
                // Disk work must finish even if the window is gone, so output errors are ignored
                let mut announce = |p: f64, step: &str| { let mut v = std::io::stdout(); let _ = writeln!(v, "{}", json!({ "ratio": p, "step": step })); let _ = v.flush(); };
                let v = installation::install(&z, "/run/rootfsbase", &mut announce);
                if let Ok(mut b) = bdi { let _ = b.kill(); let _ = b.wait(); }
                v
            })
        }
        _ => { eprintln!("usage: drives | install"); std::process::exit(2) }
    };
    if let Err(e) = result { let _ = writeln!(std::io::stdout(), "{}", json!({ "error": e })); std::process::exit(1) }
}
