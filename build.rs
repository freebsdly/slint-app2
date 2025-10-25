fn main() {
    slint_build::compile("ui/app-window.slint").expect("Slint build failed");

    // 为Android平台添加AAudio链接参数
    if std::env::var("CARGO_CFG_TARGET_OS").map_or(false, |v| v == "android") {
        println!("cargo:rustc-link-lib=aaudio");

        let mut ndk_path = "/develop/sdks/Android/Sdk/ndk/29.0.14033849/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/29";

        if cfg!(windows) {
            ndk_path = "D:\\develop\\android\\ndk\\29.0.14206865\\toolchains\\llvm\\prebuilt\\windows-x86_64\\sysroot\\usr\\lib\\aarch64-linux-android\\29";
        }

        println!("{}", format!("cargo:rustc-link-search=native={}", ndk_path));
    }
}
