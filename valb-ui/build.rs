use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let obj_path = out_dir.join("app_icon.o");

    let status = Command::new("windres")
        .args([
            "-I",
            "assets",
            "-i",
            "assets/app.rc",
            "-O",
            "coff",
            "-o",
            obj_path.to_str().expect("Valid UTF-8 OUT_DIR"),
        ])
        .status()
        .expect("Failed to execute windres.exe to embed Windows .exe icon");

    assert!(
        status.success(),
        "windres.exe failed with exit code {:?}",
        status.code()
    );

    println!(
        "cargo:rustc-link-arg-bin=valb-optimizer={}",
        obj_path.display()
    );
}
