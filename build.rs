fn version_resource() {
    println!("cargo::rerun-if-env-changed=SHUNYING_RC");
    let Some(rc) = std::env::var_os("SHUNYING_RC") else {
        return;
    };
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let numbers = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let info = format!(
        r#"1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "ProductName", "Shunying\0"
   VALUE "FileDescription", "Shunying HDR capture\0"
   VALUE "FileVersion", "{version}\0"
   VALUE "ProductVersion", "{version}\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
    );
    std::fs::write(out.join("version.rc"), info).unwrap();
    let status = std::process::Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "/fo", "version.res", "version.rc"])
        .status()
        .unwrap();
    assert!(status.success(), "Failed to compile the version resource");
    println!(
        "cargo::rustc-link-arg={}",
        out.join("version.res").display()
    );
}
fn main() {
    let mut native = cc::Build::new();
    if std::env::var_os("CARGO_FEATURE_INSTALLED").is_some() {
        native.define("SHUNYING_INSTALLED", None);
    }
    let system = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    if system == "macos" {
        native
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .flag("-Wno-deprecated-declarations")
            .files([
                "src/native/desktop.m",
                "src/native/mac_ink.m",
                "src/native/mac_menu.m",
                "src/native/mac_display.m",
                "src/media/mac_stream.m",
                "src/media/movie.m",
            ]);
        for f in [
            "AppKit",
            "Carbon",
            "ApplicationServices",
            "QuartzCore",
            "Vision",
            "AVFoundation",
            "CoreGraphics",
            "ScreenCaptureKit",
            "CoreMedia",
            "CoreImage",
            "CoreVideo",
            "Metal",
            "VideoToolbox",
            "ImageIO",
            "AudioToolbox",
            "CoreAudio",
        ] {
            println!("cargo::rustc-link-lib=framework={f}");
        }
    } else if system == "windows" {
        println!("cargo::rustc-link-arg=/MANIFEST:EMBED");
        println!(
            r#"cargo::rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"#
        );
        version_resource();
        native
            .cpp(true)
            .flag_if_supported("/std:c++20")
            .flag_if_supported("/EHsc")
            .flag_if_supported("/utf-8")
            .files([
                "src/native/desktop.cpp",
                "src/native/win_ink.cpp",
                "src/native/video_gpu.cpp",
                "src/native/win_display.cpp",
                "src/media/loopback.cpp",
            ]);
        for lib in [
            "user32",
            "uiautomationcore",
            "oleaut32",
            "shell32",
            "gdi32",
            "comctl32",
            "dwmapi",
            "dxgi",
            "d3d11",
            "dcomp",
            "d3dcompiler",
            "ole32",
            "windowsapp",
            "runtimeobject",
            "uuid",
        ] {
            println!("cargo::rustc-link-lib={lib}");
        }
    } else if system == "linux" {
        let flags = std::process::Command::new("pkg-config")
            .args([
                "--cflags",
                "--libs",
                "gtk+-3.0",
                "gio-unix-2.0",
                "libportal >= 0.11",
                "libpipewire-0.3",
                "libpulse",
                "x11",
            ])
            .output()
            .expect("pkg-config is required for Linux");
        assert!(
            flags.status.success(),
            "{}",
            String::from_utf8_lossy(&flags.stderr)
        );
        for flag in String::from_utf8(flags.stdout).unwrap().split_whitespace() {
            if let Some(lib) = flag.strip_prefix("-l") {
                println!("cargo::rustc-link-lib={lib}");
            } else if let Some(dir) = flag.strip_prefix("-L") {
                println!("cargo::rustc-link-search=native={dir}");
            } else {
                native.flag(flag);
            }
        }
        native
            .std("gnu11")
            .flag_if_supported("-Wno-deprecated-declarations")
            .files([
                "src/linux/desktop.c",
                "src/linux/stream.c",
                "src/linux/shortcuts.c",
            ]);
        println!("cargo::rerun-if-changed=src/linux");
    } else {
        panic!("Unsupported desktop platform")
    }
    println!("cargo::rerun-if-changed=src/native");
    println!("cargo::rerun-if-changed=src/media");
    native.compile("shunying_desktop");
}
