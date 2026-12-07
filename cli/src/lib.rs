use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use goblin::Object;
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
    use super::cross_linker_for;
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
}
