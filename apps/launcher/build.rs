use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=phonecam.rc");
    println!("cargo:rerun-if-changed=../../assets/PhoneCam.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let res_obj = out_dir.join("phonecam_res.o");

    let status = Command::new("windres")
        .args(["phonecam.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={}", res_obj.display());
        }
        Ok(s) => {
            println!("cargo:warning=windres exited with status {s}; icon not embedded");
        }
        Err(e) => {
            println!("cargo:warning=windres not found ({e}); icon not embedded");
        }
    }
}
