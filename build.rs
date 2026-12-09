// [Claude] 1.0.0: ONNX Runtime's Windows build (used by VoiceID) links DirectML.dll,
// which Salin never uses (VoiceID runs on the CPU). Delay-loading it means
// Windows only looks for the DLL if it is actually called, so salin.exe starts
// without a DirectML.dll beside it.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-arg=/DELAYLOAD:DirectML.dll");
        println!("cargo:rustc-link-lib=delayimp");

        // [Claude] 1.0.15 (Franz): Salin's icon on salin.exe (Explorer, the
        // desktop and Start menu shortcuts, taskbar pins). Same as Lalim's.
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icons/salin.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Could not put Salin's icon into salin.exe: {e}");
        }
    }
    println!("cargo:rerun-if-changed=icons/salin.ico");
}
