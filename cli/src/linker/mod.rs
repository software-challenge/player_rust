//! Cross-target linker preparation for `cargo build`.
//!
//! The platform-specific parts live in the linux and windows submodules
//! (compiled per host): Linux hosts use a GNU cross compiler, Windows hosts
//! download and wrap Zig.

#[cfg(not(windows))]
pub mod linux;
#[cfg(any(windows, test))]
pub mod windows;

use std::process::{Command, Stdio};

use crate::error::Result;
use crate::strategy::BuildStrategy;

/// Configures `command` with the environment variables that select the
/// cross linker for `strategy`, installing the toolchain if needed.
///
/// Does nothing when a linker is already selected via
/// `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER`.
pub fn apply_cross_linker(
    strategy: BuildStrategy,
    host_os: &str,
    host_arch: &str,
    auto_install: bool,
    command: &mut Command,
) -> Result<()> {
    if std::env::var_os("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER").is_some() {
        return Ok(());
    }

    #[cfg(not(windows))]
    if let Some(linker) = linux::cross_linker_for(strategy, host_os, host_arch) {
        linux::ensure_cross_linker(linker, auto_install)?;
        command.env("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", linker);
    }

    #[cfg(windows)]
    if windows::zig_linker_for(strategy, host_os, host_arch) {
        let (zig, linker) = windows::prepare_zig_linker(auto_install, host_arch)?;
        command
            .env("CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER", linker)
            .env("SOCHA_CROSS_LINKER_ZIG", zig);
    }

    Ok(())
}

/// Checks whether `command` exists on the host and reports `--version`
/// successfully.
pub(crate) fn command_is_available(command: &str) -> bool {
    Command::new(command)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}
