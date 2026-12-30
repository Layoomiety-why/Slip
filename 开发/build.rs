use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/slip.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");
    let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("slip-icon.o");
    let status = Command::new("windres")
        .current_dir("assets")
        .args(["-i", "app.rc", "-O", "coff", "-o"])
        .arg(&obj)
        .status()
        .unwrap();
    assert!(status.success());
    println!("cargo:rustc-link-arg-bin=slip-win32={}", obj.display());
}
