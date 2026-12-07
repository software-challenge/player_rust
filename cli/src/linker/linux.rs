//! Linux cross linking: pick the GNU cross compiler and install it with
//! apt-get when needed.

use std::process::Command;

use crate::error::{Result, SochaError};
use crate::linker::command_is_available;
use crate::strategy::BuildStrategy;

/// Returns the cross linker to use for `strategy` on this host, if any.
///
/// Only arm64 Linux hosts need a cross linker for GNU targets; x86_64
/// Linux hosts can use the native compiler directly.
pub fn cross_linker_for(strategy: BuildStrategy, os: &str, arch: &str) -> Option<&'static str> {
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

/// Ensures the cross linker is installed, installing it via
/// apt-get when `auto_install` is set.
pub fn ensure_cross_linker(linker: &str, auto_install: bool) -> Result<()> {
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

/// Installs the GNU cross toolchain with apt-get, escalating to sudo when
/// not running as root.
fn install_x86_64_gnu_cross_linker() -> Result<()> {
    if !command_is_available("apt-get") {
        return Err(SochaError::CrossLinkerInstallFailed {
            reason: "automatic installation requires apt-get (Debian or Ubuntu)".to_owned(),
        });
    }

    let uid = Command::new("id")
        .arg("-u")
        .output()
        .map_err(|error| SochaError::CrossLinkerInstallFailed {
            reason: format!(
                "unable to determine whether elevated privileges are available: {error}"
            ),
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
