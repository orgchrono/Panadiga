use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

fn main() {
    ensure_frontend_built();

    println!("cargo:rerun-if-env-changed=PANADIGA_SKIP_FRONTEND_BUILD");
    println!("cargo:rerun-if-changed=../src");
    println!("cargo:rerun-if-changed=../package.json");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=tauri.android.conf.json");

    #[cfg(windows)]
    {
        let attrs = tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
        tauri_build::try_build(attrs).expect("failed to run tauri-build");
    }
    #[cfg(not(windows))]
    {
        tauri_build::build();
    }
}

/// Automatically compiles the React / TypeScript frontend before packaging the native binary
/// if `../dist` is missing or if sources in `../src` have been modified.
fn ensure_frontend_built() {
    let is_android = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android");
    let dist_index = if is_android {
        Path::new("../dist-android/index.html")
    } else {
        Path::new("../dist/index.html")
    };
    if dist_index.exists() && std::env::var("PANADIGA_SKIP_FRONTEND_BUILD").as_deref() == Ok("1") {
        return;
    }
    let mut needs_build = !dist_index.exists();

    if !needs_build
        && let Ok(meta) = dist_index.metadata()
        && let Ok(dist_time) = meta.modified()
        && is_src_newer(dist_time)
    {
        needs_build = true;
    }

    if needs_build {
        let build_script = if is_android { "build:android" } else { "build" };
        println!(
            "cargo:warning=[PANADIGA] Building React/TypeScript frontend (apps/desktop, script={})...",
            build_script
        );
        let npm_cmd = if cfg!(windows) { "npm.cmd" } else { "npm" };
        let status = Command::new(npm_cmd)
            .current_dir("..")
            .args(["run", build_script])
            .status()
            .expect("Failed to execute frontend build script in apps/desktop");

        if !status.success() {
            panic!(
                "[PANADIGA] Frontend build failed with exit code: {}",
                status
            );
        }
    }
}

fn is_src_newer(dist_time: SystemTime) -> bool {
    let src_dir = Path::new("../src");
    if !src_dir.exists() {
        return false;
    }
    check_dir_newer(src_dir, dist_time)
}

fn is_ignored_frontend_test(path: &Path, is_dir: bool) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if is_dir {
        return name == "test";
    }
    name.ends_with(".test.ts") || name.ends_with(".test.tsx")
}

fn check_dir_newer(dir: &Path, threshold: SystemTime) -> bool {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_dir = path.is_dir();
            if is_ignored_frontend_test(&path, is_dir) {
                continue;
            }
            if is_dir {
                if check_dir_newer(&path, threshold) {
                    return true;
                }
            } else if let Ok(meta) = path.metadata()
                && let Ok(modified) = meta.modified()
                && modified > threshold
            {
                return true;
            }
        }
    }
    false
}
