// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::{Path, PathBuf};
use std::{env, fs, process::Command};

fn resource_compiler() -> PathBuf {
    if let Some(path) = env::var_os("RC") {
        return PathBuf::from(path);
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        return if cfg!(windows) {
            "windres".into()
        } else {
            "x86_64-w64-mingw32-windres".into()
        };
    }
    if let Some(base) = env::var_os("ProgramFiles(x86)") {
        let sdk = Path::new(&base).join("Windows Kits/10/bin");
        let mut versions: Vec<_> = fs::read_dir(sdk)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("x64/rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        if let Some(tool) = versions.pop() {
            return tool;
        }
    }
    "rc.exe".into()
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-env-changed=RC");
    for src in ["../docs/codex-shot/app-icon.png", "app.manifest", "app.rc"] {
        println!("cargo:rerun-if-changed={src}");
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let png = fs::read("../docs/codex-shot/app-icon.png").unwrap();
    // Store the installed app's original 256 px PNG directly in a single-entry ICO.
    assert_eq!(&png[16..24], &[0, 0, 1, 0, 0, 0, 1, 0]);
    let mut ico = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
    ico.extend((png.len() as u32).to_le_bytes());
    ico.extend(22u32.to_le_bytes());
    ico.extend(png);
    fs::write(dir.join("app.ico"), ico).unwrap();
    for name in ["app.rc", "app.manifest"] {
        fs::copy(name, dir.join(name)).unwrap();
    }
    let mut cmd = Command::new(resource_compiler());
    let file = if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        cmd.args(["-i", "app.rc", "-o", "app.o", "-O", "coff"]);
        "app.o"
    } else {
        cmd.args(["/nologo", "/foapp.res", "app.rc"]);
        "app.res"
    };
    assert!(
        cmd.current_dir(&dir)
            .status()
            .expect("Windows resource compiler")
            .success()
    );
    println!(
        "cargo:rustc-link-arg-bin=codex-shot-windows={}",
        dir.join(file).display()
    );
}
