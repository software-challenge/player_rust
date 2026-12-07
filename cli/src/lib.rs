use std::fs::{self, OpenOptions};
#[cfg(windows)]
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use goblin::Object;
#[cfg(windows)]
use sha2::{Digest, Sha256};
use zip::{write::SimpleFileOptions, ZipWriter};

use crate::error::{Result, SochaError};
use crate::strategy::{BuildStrategy, is_target_installed};

pub mod cliargs;
pub mod error;
pub mod strategy;

pub fn zip_client(output_path: &Path, bin_path: &Path, name: String) -> Result<()> {

    let mut zip_path = if output_path.is_dir() {
        output_path.join(&name)
    } else {
        output_path.to_path_buf()
    };

    zip_path.set_extension("zip");

    let zip_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&zip_path)?;

    let mut bin_file = OpenOptions::new()
        .read(true)
        .open(&bin_path)?;

    let mut zip = ZipWriter::new(zip_file);
    zip.start_file("start.sh", SimpleFileOptions::default())?;
    zip.write_all(
        format!("#!/bin/sh\nchmod +x {name}\n./{name} \"$@\"").as_bytes(),
    )?;
    zip.start_file(&name, SimpleFileOptions::default())?;
    std::io::copy(&mut bin_file, &mut zip)?;
    zip.finish()?;

    Ok(())
}

pub fn build(path: &Path, strategy: BuildStrategy, features: &Option<String>, auto_install: bool) -> Result<()> {
    match (is_target_installed(strategy), auto_install) {
        // Target is already installed.
        (Ok(true), _) => {}

        // Target is not installed and auto-install is disabled.
        (Ok(false), false) | (Err(_), false) => {
            return Err(SochaError::TargetNotFound(strategy.target().to_string()));
        }

        // Target is missing or its installation state is unknown, but auto-install is enabled.
        (Ok(false), true) => {
            install_target(&strategy)?;
        }
        (Err(e), true) => {
            eprintln!(
                "Unable to determine if target `{}` is installed: {e}. Attempting installation...",
                strategy.target()
            );
            install_target(&strategy)?;
        }
    }

    let toml_path = {
        let mut p = path.to_path_buf();
        p.set_file_name("Cargo.toml");
        p
    };

    if !toml_path.exists() {
        return Err(SochaError::CargoTomlNotFound(toml_path));
    }

    let mut command = std::process::Command::new("cargo");
    command.arg("build")
        .arg("--manifest-path")
        .arg(&toml_path)
        .arg("--target").arg(strategy.target())
        .arg("--release");

    if std::env::var_os("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER").is_none() {
        if let Some(linker) =
            cross_linker_for(strategy, std::env::consts::OS, std::env::consts::ARCH)
        {
            ensure_cross_linker(linker, auto_install)?;
            command.env("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", linker);
        }
    }

    #[cfg(windows)]
    if std::env::var_os("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER").is_none()
        && windows_zig_linker_for(strategy, std::env::consts::OS, std::env::consts::ARCH)
    {
        let (zig, linker) = prepare_windows_zig_linker(auto_install, std::env::consts::ARCH)?;
        command
            .env("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", linker)
            .env("SOCHA_CROSS_LINKER_ZIG", zig);
    }

    if let Some(flags) = strategy.rustflags() {
        command.env("RUSTFLAGS", flags);
    }

    if let Some(f) = features {
        command.arg("--features")
        .arg(f);
    } 

    let status = command.status()?;

    if status.success() {
        Ok(())
    } else {
        Err(SochaError::CargoBuild { status })
    }
}

fn cross_linker_for(strategy: BuildStrategy, os: &str, arch: &str) -> Option<&'static str> {
    if os == "linux"
        && arch == "aarch64"
        && matches!(
            strategy,
            BuildStrategy::GnuDynamic | BuildStrategy::GnuStatic
        )
    {
        Some("x86_64-linux-gnu-gcc")
    } else {
        None
    }
}

#[cfg(any(windows, test))]
fn windows_zig_linker_for(strategy: BuildStrategy, os: &str, arch: &str) -> bool {
    os == "windows"
        && matches!(arch, "x86_64" | "aarch64")
        && matches!(
            strategy,
            BuildStrategy::GnuDynamic | BuildStrategy::GnuStatic
        )
}

#[cfg(windows)]
const ZIG_VERSION: &str = "0.17.1";
#[cfg(windows)]
fn zig_archive_sha256(arch: &str) -> Option<&'static str> {
    match arch {
        "x86_64" => Some("b03f477a1943673e02aca0f570e8030dffd536ce1f45cbc4d3326ec31159562e"),
        "aarch64" => Some("4789895bdb1e312a2ea73b2a7c0a0cc8d2ab62ba6976e834a7c54cf443377c15"),
        _ => None,
    }
}

#[cfg(windows)]
fn prepare_windows_zig_linker(auto_install: bool, host_arch: &str) -> Result<(PathBuf, PathBuf)> {
    let zig = ensure_windows_zig(auto_install, host_arch)?;
    let linker = windows_toolchain_cache_dir(host_arch).join("socha-cli-linker.exe");
    fs::create_dir_all(linker.parent().expect("linker path has a parent"))?;
    fs::copy(std::env::current_exe()?, &linker)?;
    Ok((zig, linker))
}

#[cfg(windows)]
fn ensure_windows_zig(auto_install: bool, host_arch: &str) -> Result<PathBuf> {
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
    let cache_dir = windows_toolchain_cache_dir(archive_arch);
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

#[cfg(windows)]
fn powershell_literal(value: &str) -> String {
    value.replace('\'', "''")
}

#[cfg(windows)]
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

#[cfg(windows)]
fn windows_toolchain_cache_dir(arch: &str) -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("socha-cli")
        .join(format!("zig-{arch}-{ZIG_VERSION}"))
}

fn ensure_cross_linker(linker: &str, auto_install: bool) -> Result<()> {
    if command_is_available(linker) {
        return Ok(());
    }

    if !auto_install {
        return Err(SochaError::CrossLinkerInstallFailed {
            reason: format!(
                "`{linker}` is missing; rerun with `--auto-install-target` to install it"
            ),
        });
    }

    install_x86_64_gnu_cross_linker()?;

    if command_is_available(linker) {
        Ok(())
    } else {
        Err(SochaError::CrossLinkerInstallFailed {
            reason: format!("`{linker}` is still unavailable after installation"),
        })
    }
}

fn command_is_available(command: &str) -> bool {
    Command::new(command)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn install_x86_64_gnu_cross_linker() -> Result<()> {
    if !command_is_available("apt-get") {
        return Err(SochaError::CrossLinkerInstallFailed {
            reason: "automatic installation requires apt-get (Debian or Ubuntu)".to_owned(),
        });
    }

    let uid = Command::new("id").arg("-u").output().map_err(|error| {
        SochaError::CrossLinkerInstallFailed {
            reason: format!(
                "unable to determine whether elevated privileges are available: {error}"
            ),
        }
    })?;
    if !uid.status.success() {
        return Err(SochaError::CrossLinkerInstallFailed {
            reason: format!("`id -u` failed with status {}", uid.status),
        });
    }

    let is_root = String::from_utf8_lossy(&uid.stdout).trim() == "0";
    let (program, prefix): (&str, &[&str]) = if is_root {
        ("apt-get", &[])
    } else {
        ("sudo", &["apt-get"])
    };

    for args in [
        &["update"][..],
        &[
            "install",
            "--no-install-recommends",
            "-y",
            "gcc-x86-64-linux-gnu",
            "libc6-dev-amd64-cross",
        ][..],
    ] {
        let status = Command::new(program)
            .args(prefix)
            .args(args)
            .status()
            .map_err(|error| SochaError::CrossLinkerInstallFailed {
                reason: format!("failed to run `{program}`: {error}"),
            })?;
        if !status.success() {
            return Err(SochaError::CrossLinkerInstallFailed {
                reason: format!("`{program}` exited with status {status}"),
            });
        }
    }

    Ok(())
}

fn install_target(strategy: &BuildStrategy) -> Result<()> {
    let target = strategy.target();

    let status = std::process::Command::new("rustup")
        .arg("target")
        .arg("add")
        .arg(target)
        .status()
        .map_err(|e| SochaError::TargetInstallFailed {
            target: target.to_string(),
            reason: e.to_string(),
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(SochaError::TargetInstallFailed {
            target: target.to_string(),
            reason: format!("rustup exited with status {status}").into(),
        })
    }
}

pub fn resolve_bin_name(input_path: &Path) -> Result<String> {
    let toml_path = {
        let mut p = input_path.to_path_buf();
        p.set_file_name("Cargo.toml");
        p
    };
    if !toml_path.exists() {
        return Err(SochaError::CargoTomlNotFound(toml_path));
    }
    let mut cargo_toml_file = OpenOptions::new().read(true).open(&toml_path)?;
    let mut buffer = String::new();
    cargo_toml_file.read_to_string(&mut buffer)?;

    let parsed_toml: toml::Table = buffer.parse()?;

    let bins = parsed_toml
        .get("bin")
        .and_then(toml::Value::as_array);

    if let Some(arr) = bins {
        for bin in arr {
            if bin.get("path").and_then(toml::Value::as_str) == Some("src/main.rs") {
                if let Some(name) = bin.get("name").and_then(toml::Value::as_str) {
                    return Ok(String::from(name));
                }
            }
        }
    }

    Ok(parsed_toml
            .get("package")
            .and_then(|package| package.get("name"))
            .and_then(toml::Value::as_str).ok_or(SochaError::NameNotFound(toml_path))?.to_owned())
}

pub fn resolve_bin_path(strategy: &BuildStrategy, input_path: &Path, name: &str) -> Result<PathBuf> { 
    let project_dir = if input_path.is_file() {
        input_path.parent().unwrap_or(Path::new(""))
    } else {
        input_path
    };

    let mut bin_path = project_dir
        .join("target")
        .join(strategy.target())
        .join("release")
        .join(&name);

    if !bin_path.exists() {
        bin_path = project_dir
            .join("target")
            .join("release")
            .join(&name);
    }

    if !bin_path.exists() {
        Err(SochaError::BinaryNotFound(bin_path))
    } else {
        Ok(bin_path)
    }
}

pub fn check_dyn_link(bin_path: &Path) -> Result<bool> {
    if !bin_path.exists() {
        return Err(SochaError::BinaryNotFound(bin_path.to_path_buf()));
    }

    let bytes = fs::read(bin_path)?;
    match Object::parse(&bytes).map_err(|goblin_error| SochaError::DynLinkVerificationFaild(format!("goblin faild to parse: {:?}", goblin_error)))? {
            Object::Elf(elf) => {
                let dyn_link_path = elf.interpreter;
                println!("The binary links to: {}. expected: /lib64/ld-linux-x86-64.so.2", dyn_link_path.unwrap_or(""));
                Ok(Some("/lib64/ld-linux-x86-64.so.2") == dyn_link_path)
            },
            Object::Unknown(magic) => { 
                Err(SochaError::DynLinkVerificationFaild(format!("unknown magic: {}", magic)))
            },
            _ => { 
                Err(SochaError::DynLinkVerificationFaild("Unsuported Object!".to_owned()))
            }
    }

}

#[cfg(test)]
mod tests {
    use super::{cross_linker_for, windows_zig_linker_for};
    use crate::strategy::BuildStrategy;

    #[test]
    fn arm64_linux_uses_x86_64_gnu_cross_linker() {
        assert_eq!(
            cross_linker_for(BuildStrategy::GnuDynamic, "linux", "aarch64"),
            Some("x86_64-linux-gnu-gcc")
        );
        assert_eq!(
            cross_linker_for(BuildStrategy::GnuStatic, "linux", "aarch64"),
            Some("x86_64-linux-gnu-gcc")
        );
        assert_eq!(
            cross_linker_for(BuildStrategy::MuslStatic, "linux", "aarch64"),
            None
        );
        assert_eq!(
            cross_linker_for(BuildStrategy::GnuDynamic, "linux", "x86_64"),
            None
        );
    }

    #[test]
    fn windows_x86_64_and_arm64_use_zig_for_gnu_targets() {
        assert!(windows_zig_linker_for(
            BuildStrategy::GnuDynamic,
            "windows",
            "x86_64"
        ));
        assert!(windows_zig_linker_for(
            BuildStrategy::GnuStatic,
            "windows",
            "x86_64"
        ));
        assert!(!windows_zig_linker_for(
            BuildStrategy::MuslStatic,
            "windows",
            "x86_64"
        ));
        assert!(!windows_zig_linker_for(
            BuildStrategy::GnuDynamic,
            "windows",
            "arm"
        ));
        assert!(windows_zig_linker_for(
            BuildStrategy::GnuDynamic,
            "windows",
            "aarch64"
        ));
    }
}
