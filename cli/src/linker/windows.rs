//! Windows cross linking: download Zig and use the CLI binary itself as
//! the linker for GNU targets.
//!
//! The CLI is copied to `socha-cli-linker.exe` in the toolchain cache; when
//! launched under that name it forwards the link invocation to Zig's
//! `cc` (see [`run_linker_wrapper_if_needed`]).

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::error::{Result, SochaError};
use crate::linker::command_is_available;
use crate::strategy::BuildStrategy;

pub const ZIG_VERSION: &str = "0.17.1";

/// Returns true when Windows GNU targets should link through Zig.
pub fn zig_linker_for(strategy: BuildStrategy, os: &str, arch: &str) -> bool {
    os == "windows"
        && matches!(arch, "x86_64" | "aarch64")
        && matches!(
            strategy,
            BuildStrategy::GnuDynamic | BuildStrategy::GnuStatic
        )
}

/// Prepares the Zig linker for the given host architecture: returns the
/// path to `zig.exe` and the path of the copied CLI linker binary.
pub fn prepare_zig_linker(auto_install: bool, host_arch: &str) -> Result<(PathBuf, PathBuf)> {
    let zig = ensure_zig(auto_install, host_arch)?;
    let linker = toolchain_cache_dir(host_arch).join("socha-cli-linker.exe");
    fs::create_dir_all(linker.parent().expect("linker path has a parent"))?;
    fs::copy(std::env::current_exe()?, &linker)?;
    Ok((zig, linker))
}

/// Locates or downloads Zig for the given host architecture.
pub fn ensure_zig(auto_install: bool, host_arch: &str) -> Result<PathBuf> {
    if command_is_available("zig") {
        return Ok(PathBuf::from("zig.exe"));
    }

    let archive_arch = match host_arch {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        _ => {
            return Err(SochaError::CrossLinkerInstallFailed {
                reason: format!(
                    "Zig downloads are not available for Windows architecture `{host_arch}`"
                ),
            });
        }
    };
    let expected_sha256 = zig_archive_sha256(archive_arch).expect("supported Zig architecture");
    let cache_dir = toolchain_cache_dir(archive_arch);
    let zig = cache_dir
        .join(format!("zig-{archive_arch}-windows-{ZIG_VERSION}"))
        .join("zig.exe");
    if zig.is_file() {
        return Ok(zig);
    }

    if !auto_install {
        return Err(SochaError::CrossLinkerInstallFailed {
            reason: "Zig is required for Windows builds; rerun with `--auto-install-target` to download it".to_owned(),
        });
    }

    fs::create_dir_all(&cache_dir)?;
    let archive_path = cache_dir.join(format!("zig-{archive_arch}-{ZIG_VERSION}.zip"));
    let url = format!(
        "https://ziglang.org/download/{ZIG_VERSION}/zig-{archive_arch}-windows-{ZIG_VERSION}.zip"
    );
    let output_path = powershell_literal(&archive_path.to_string_lossy());
    let script = format!(
        "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri '{url}' -OutFile '{output_path}'"
    );
    eprintln!("Downloading Zig {ZIG_VERSION} for Windows {archive_arch} GNU linking...");
    let status = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .status()
        .map_err(|error| SochaError::CrossLinkerInstallFailed {
            reason: format!("failed to download Zig: {error}"),
        })?;
    if !status.success() {
        return Err(SochaError::CrossLinkerInstallFailed {
            reason: format!("PowerShell failed to download Zig with status {status}"),
        });
    }

    let actual_sha256 = sha256_file(&archive_path)?;
    if actual_sha256 != expected_sha256 {
        return Err(SochaError::CrossLinkerInstallFailed {
            reason: format!("downloaded Zig archive checksum mismatch: {actual_sha256}"),
        });
    }

    let mut archive = zip::ZipArchive::new(File::open(&archive_path)?)?;
    archive.extract(&cache_dir)?;
    drop(archive);
    fs::remove_file(&archive_path)?;

    if zig.is_file() {
        Ok(zig)
    } else {
        Err(SochaError::CrossLinkerInstallFailed {
            reason: "Zig archive did not contain the expected zig.exe".to_owned(),
        })
    }
}

/// When this binary is launched as `socha-cli-linker.exe` (i.e. as the
/// linker for the cross build), forward the link invocation to Zig's `cc`.
pub fn run_linker_wrapper_if_needed() {
    let is_linker = std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name == std::ffi::OsStr::new("socha-cli-linker.exe"))
        })
        .unwrap_or(false);
    if !is_linker {
        return;
    }

    let zig = std::env::var_os("SOCHA_CROSS_LINKER_ZIG").unwrap_or_else(|| {
        eprintln!("SOCHA_CROSS_LINKER_ZIG is not set");
        std::process::exit(1);
    });
    let mut command = Command::new(zig);
    command
        .args([
            "cc",
            "-target",
            "x86_64-linux-gnu.2.17",
            "-Wl,--dynamic-linker=/lib64/ld-linux-x86-64.so.2",
        ])
        .args(zig_linker_args(std::env::args_os().skip(1)));

    match command.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("Could not run Zig as the x86_64 Linux linker: {error}");
            std::process::exit(1);
        }
    }
}

/// Filter out linker arguments that Zig cannot handle.
fn zig_linker_args(
    args: impl Iterator<Item = OsString>,
) -> impl Iterator<Item = OsString> {
    // Zig's linker warns on rustc's legacy optimization flag, which downstream builds may deny.
    args.filter(|arg| arg != std::ffi::OsStr::new("-Wl,-O1"))
}

fn zig_archive_sha256(arch: &str) -> Option<&'static str> {
    match arch {
        "x86_64" => Some("b03f477a1943673e02aca0f570e8030dffd536ce1f45cbc4d3326ec31159562e"),
        "aarch64" => Some("4789895bdb1e312a2ea73b2a7c0a0cc8d2ab62ba6976e834a7c54cf443377c15"),
        _ => None,
    }
}

fn powershell_literal(value: &str) -> String {
    value.replace('\'', "''")
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }
    let mut hex = String::with_capacity(64);
    for byte in hasher.finalize() {
        hex.push(char::from(b"0123456789abcdef"[(byte >> 4) as usize]));
        hex.push(char::from(b"0123456789abcdef"[(byte & 0x0f) as usize]));
    }
    Ok(hex)
}

fn toolchain_cache_dir(arch: &str) -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("socha-cli")
        .join(format!("zig-{arch}-{ZIG_VERSION}"))
}

#[cfg(test)]
mod tests {
    use super::{zig_linker_for, zig_linker_args};
    use crate::strategy::BuildStrategy;
    use std::ffi::OsString;

    #[test]
    fn windows_x86_64_and_arm64_use_zig_for_gnu_targets() {
        assert!(zig_linker_for(BuildStrategy::GnuDynamic, "windows", "x86_64"));
        assert!(zig_linker_for(BuildStrategy::GnuStatic, "windows", "x86_64"));
        assert!(!zig_linker_for(BuildStrategy::MuslStatic, "windows", "x86_64"));
        assert!(!zig_linker_for(BuildStrategy::GnuDynamic, "windows", "arm"));
        assert!(zig_linker_for(BuildStrategy::GnuDynamic, "windows", "aarch64"));
    }

    #[test]
    fn removes_legacy_linker_optimization_flag_only() {
        let args = ["-Wl,-O1", "-o", "output"].map(OsString::from);

        assert_eq!(
            zig_linker_args(args.into_iter()).collect::<Vec<_>>(),
            ["-o", "output"].map(OsString::from)
        );
    }
}
