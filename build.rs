fn main() {
    println!("cargo:rerun-if-changed=design/RustCap-Glass.ico");
    println!("cargo:rerun-if-env-changed=RC");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let rc = out.join("icon.rc");
    let res = out.join("icon.res");
    std::fs::write(&rc, "1 ICON \"design/RustCap-Glass.ico\"\n").unwrap();
    let compiler = std::env::var_os("RC")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            let sdk = std::path::PathBuf::from(std::env::var_os("ProgramFiles(x86)")?)
                .join("Windows Kits/10/bin");
            std::fs::read_dir(sdk)
                .ok()?
                .flatten()
                .map(|v| v.path().join("x64/rc.exe"))
                .filter(|p| p.is_file())
                .max()
        })
        .unwrap_or_else(|| "rc.exe".into());
    assert!(
        std::process::Command::new(compiler)
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg(rc)
            .status()
            .expect("Windows SDK rc.exe")
            .success()
    );
    println!("cargo:rustc-link-arg-bin=RustCap={}", res.display());
    let root = std::env::current_dir()
        .unwrap()
        .join("target/static/x64-rustcap");
    println!("cargo:rerun-if-changed=src/media.c");
    cc::Build::new()
        .include(root.join("include"))
        .flag("/utf-8")
        .flag("/std:c17")
        .file("src/media.c")
        .compile("media");
    println!(
        "cargo:rustc-link-search=native={}",
        root.join("lib").display()
    );
    for l in ["avformat", "avcodec", "swscale", "avutil", "libx264"] {
        println!("cargo:rustc-link-lib=static={l}");
    }
    for l in [
        "bcrypt", "secur32", "ws2_32", "mfplat", "mfuuid", "strmiids", "ole32", "oleaut32",
        "user32", "dxva2", "crypt32", "shell32", "shlwapi", "vfw32", "winmm", "advapi32",
        "cfgmgr32",
    ] {
        println!("cargo:rustc-link-lib={l}");
    }
}
