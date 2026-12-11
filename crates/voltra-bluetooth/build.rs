use std::{env, path::PathBuf, process::Command};
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() {
    println!("cargo:rerun-if-changed=src/apple.cpp");
    println!("cargo:rerun-if-changed=src/bridge.cpp");
    println!("cargo:rerun-if-changed=device_protocols");
    if env::var("TARGET").unwrap() != "x86_64-pc-windows-msvc" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let vs = Command::new(
        PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap())
            .join(r"Microsoft Visual Studio\Installer\vswhere.exe"),
    )
    .args([
        "-latest",
        "-products",
        "*",
        "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "-property",
        "installationPath",
        "-utf8",
    ])
    .output()
    .unwrap();
    let root = String::from_utf8(vs.stdout).unwrap();
    let src = env::current_dir().unwrap();
    let files: Vec<_> = ["src", "device_protocols", "device_protocols/drivers"]
        .into_iter()
        .flat_map(|d| std::fs::read_dir(src.join(d)).unwrap())
        .map(|e| e.unwrap().path())
        .collect();
    let modified = |p: &std::path::Path| p.metadata().unwrap().modified().unwrap();
    let headers = files
        .iter()
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("h" | "inc")))
        .map(|p| modified(p))
        .max()
        .unwrap();
    let mut args = String::new();
    let mut objs = Vec::new();
    for p in files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "cpp"))
    {
        let obj = p
            .with_extension("obj")
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let dest = out.join(&obj);
        if !dest.exists() || modified(&dest) < modified(p).max(headers) {
            args.push_str(&format!(" \"{}\"", p.display()));
        }
        objs.push(obj);
    }
    let compile = if args.is_empty() {
        String::new()
    } else {
        std::fs::write(out.join("compile.rsp"), args).unwrap();
        "cl /nologo /MP4 /std:c++20 /utf-8 /DNOMINMAX /EHsc /O2 /MD /c @compile.rsp && ".into()
    };
    let cmd = format!(
        r#"call "{}\VC\Auxiliary\Build\vcvars64.bat" && {}lib /nologo /out:apple.lib {}"#,
        root.trim(),
        compile,
        objs.join(" ")
    );
    assert!(
        Command::new("cmd.exe")
            .current_dir(&out)
            .args(["/d", "/c"])
            .raw_arg(cmd)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=apple");
    println!("cargo:rustc-link-lib=windowsapp");
    for lib in [
        "cfgmgr32",
        "oleaut32",
        "runtimeobject",
        "ws2_32",
        "winhttp",
        "bcrypt",
        "version",
        "advapi32",
        "user32",
        "shell32",
        "hid",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
#[cfg(windows)]
use std::os::windows::process::CommandExt;
