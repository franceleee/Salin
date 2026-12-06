//! Packs salin.exe and libmpv-2.dll (the VoiceID player) into the installer.
//! Build Salin first (build.bat or Build-Salin.ps1). libmpv-2.dll comes from SALIN_MPV_DLL,
//! else the repo's mpv folder, else the build PC's toolchain folder.
use std::io::Write;
use std::path::{Path, PathBuf};

fn first(c: &[PathBuf]) -> Option<PathBuf> {
    c.iter().find(|p| !p.as_os_str().is_empty() && p.is_file()).cloned()
}

fn add(zw: &mut zip::ZipWriter<std::fs::File>, name: &str, file: &Path) {
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    zw.start_file(name, opts).unwrap();
    zw.write_all(&std::fs::read(file).unwrap()).unwrap();
    println!("cargo:rerun-if-changed={}", file.display());
}

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).parent().unwrap().to_path_buf();
    let env = |k: &str| std::env::var(k).map(PathBuf::from).unwrap_or_default();
    let exe = first(&[env("SALIN_EXE"), root.join("target").join("release").join("salin.exe")])
        .expect("salin.exe not found: build Salin first (Build-Salin.ps1, the full build), then the installer");
    // [Claude] 1.0.11: build.bat and watch.bat make a quick build; Setup is
    // packed from the full release build only.
    let quick = root.join("target").join("release").join("salin.exe.quick");
    if std::env::var_os("SALIN_EXE").is_none() && quick.is_file() {
        panic!("target\\release\\salin.exe is a quick build (build.bat / watch.bat). Run Build-Salin.ps1 (without -Quick) for the full release build, then build Salin Setup.");
    }
    println!("cargo:rerun-if-changed={}", quick.display());
    let mpv = first(&[env("SALIN_MPV_DLL"), root.join("mpv").join("libmpv-2.dll"), PathBuf::from(r"E:\dev\toolchains\Media\mpv\libmpv-2.dll")])
        .expect("libmpv-2.dll not found: set SALIN_MPV_DLL to its full path");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("payload.zip");
    let mut zw = zip::ZipWriter::new(std::fs::File::create(&out).unwrap());
    add(&mut zw, "salin.exe", &exe);
    add(&mut zw, "libmpv-2.dll", &mpv);
    zw.finish().unwrap();
    println!("cargo:rerun-if-env-changed=SALIN_EXE");
    println!("cargo:rerun-if-env-changed=SALIN_MPV_DLL");
}
