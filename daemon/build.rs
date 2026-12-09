use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../native/zeta_tune.c");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj = out_dir.join("zeta_tune.o");
    let lib = out_dir.join("libzeta_tune.a");

    let cc = env::var("CC").unwrap_or_else(|_| {
        let target = env::var("TARGET").unwrap_or_default();
        let host = env::var("HOST").unwrap_or_default();
        if target.contains("aarch64") && !host.contains("aarch64") {
            "aarch64-linux-gnu-gcc".to_string()
        } else {
            "gcc".to_string()
        }
    });

    let status = Command::new(&cc)
        .args(["-O3", "-c", "../native/zeta_tune.c", "-o"])
        .arg(&obj)
        .status()
        .expect("failed to invoke C compiler for zeta_tune.c");
    assert!(status.success(), "C compilation failed");

    let ar = env::var("AR").unwrap_or_else(|_| "ar".to_string());
    let ar_status = Command::new(&ar)
        .args(["rcs"])
        .arg(&lib)
        .arg(&obj)
        .status()
        .expect("failed to run ar");
    assert!(ar_status.success(), "ar failed");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=zeta_tune");
}
