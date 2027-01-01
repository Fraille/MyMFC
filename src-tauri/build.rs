fn main() {
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let file = "src/platform/unix/notifications.m";
        println!("cargo:rerun-if-changed={file}");
        cc::Build::new()
            .file(file)
            .file("src/platform/unix/metal.m")
            .file("src/platform/unix/energy.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("mymfc_notifications");
        println!("cargo:rerun-if-changed=src/platform/unix/metal.m");
        println!("cargo:rerun-if-changed=src/platform/unix/energy.m");
        println!("cargo:rerun-if-changed=src/platform/unix/smc");
        cc::Build::new()
            .file("src/platform/unix/smc/GPUTemperature.c")
            .compile("mymfc_gpu_temperature");
        println!("cargo:rustc-link-lib=framework=IOKit");
        println!("cargo:rustc-link-lib=framework=Metal");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-lib=framework=UserNotifications");
    }
    tauri_build::build()
}
