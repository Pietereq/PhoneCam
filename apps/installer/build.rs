use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=installer.rc");
    println!("cargo:rerun-if-changed=../../assets/PhoneCam.ico");
    println!("cargo:rerun-if-changed=../../dist/PhoneCam.exe");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "msvc" {
        let res_file = out_dir.join("installer_res.res");
        if let Ok(s) = Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&res_file)
            .arg("installer.rc")
            .status()
        {
            if s.success() {
                println!("cargo:rustc-link-arg={}", res_file.display());
                return;
            }
        }
    }

    let res_obj = out_dir.join("installer_res.o");
    if let Ok(s) = Command::new("windres")
        .args(["installer.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status()
    {
        if s.success() {
            println!("cargo:rustc-link-arg={}", res_obj.display());
        }
    }
}
