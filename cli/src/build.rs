use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use zip::{write::SimpleFileOptions, ZipWriter};

use crate::error::{Result, SochaError};
use crate::linker::apply_cross_linker;
use crate::strategy::{BuildStrategy, is_target_installed};

/// Writes a zip archive containing the compiled client binary and a
/// `start.sh` launcher script into `output_path`.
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

    let mut bin_file = OpenOptions::new().read(true).open(bin_path)?;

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

/// Builds the client project with the given strategy, ensuring the target
/// and cross-linker are installed first if needed.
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

    let toml_path = cargo_toml_path(path);

    if !toml_path.exists() {
        return Err(SochaError::CargoTomlNotFound(toml_path));
    }

    let mut command = Command::new("cargo");
    command
        .arg("build")
        .arg("--manifest-path")
        .arg(&toml_path)
        .arg("--target")
        .arg(strategy.target())
        .arg("--release");

    apply_cross_linker(
        strategy,
        std::env::consts::OS,
        std::env::consts::ARCH,
        auto_install,
        &mut command,
    )?;

    if let Some(flags) = strategy.rustflags() {
        command.env("RUSTFLAGS", flags);
    }

    if let Some(f) = features {
        command.arg("--features").arg(f);
    }

    let status = command.status()?;

    if status.success() {
        Ok(())
    } else {
        Err(SochaError::CargoBuild { status })
    }
}

/// Adds the strategy's target to rustup.
fn install_target(strategy: &BuildStrategy) -> Result<()> {
    let target = strategy.target();

    let status = Command::new("rustup")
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
            reason: format!("rustup exited with status {status}"),
        })
    }
}

/// Path of the project's `Cargo.toml`, derived from a path anywhere inside
/// the project.
fn cargo_toml_path(path: &Path) -> PathBuf {
    let mut p = path.to_path_buf();
    p.set_file_name("Cargo.toml");
    p
}

/// Determines the name of the client's main binary from the project's
/// `Cargo.toml`: an explicit `[[bin]]` with `path = "src/main.rs"`, falling
/// back to the package name.
pub fn resolve_bin_name(input_path: &Path) -> Result<String> {
    let toml_path = cargo_toml_path(input_path);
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
            if bin.get("path").and_then(toml::Value::as_str) == Some("src/main.rs")
                && let Some(name) = bin.get("name").and_then(toml::Value::as_str)
            {
                return Ok(String::from(name));
            }
        }
    }

    Ok(parsed_toml
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
        .ok_or(SochaError::NameNotFound(toml_path))?
        .to_owned())
}

/// Locates the compiled release binary for `name`, preferring the
/// target-specific directory over plain `target/release`.
pub fn resolve_bin_path(strategy: &BuildStrategy, input_path: &Path, name: &str) -> Result<PathBuf> {
    let project_dir = if input_path.is_file() {
        input_path.parent().unwrap_or(Path::new(""))
    } else {
        input_path
    };

    let target_dir = project_dir.join("target");
    let mut bin_path = target_dir
        .join(strategy.target())
        .join("release")
        .join(name);

    if !bin_path.exists() {
        bin_path = target_dir.join("release").join(name);
    }

    if !bin_path.exists() {
        Err(SochaError::BinaryNotFound(bin_path))
    } else {
        Ok(bin_path)
    }
}
