fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");

    // Proxy-DLL hardening on Windows MSVC builds: restrict initial DLL search to System32.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg-bin=DarkVoid=/DEPENDENTLOADFLAG:0x800");
    }

    tauri_build::build();
}
