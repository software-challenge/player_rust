use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;

use thiserror::Error;
use zip::result::ZipError;

/// The one error type every function in this crate returns.
#[derive(Error, Debug)]
pub enum SochaError {
    /// Generic I/O failure (file not found, permissions, ...)
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    /// The project's Cargo.toml was not found at the expected path
    #[error("Cargo.toml not found at {0} — is the input pointing at a valid Rust project?")]
    CargoTomlNotFound(PathBuf),

    /// No `name` field could be read from Cargo.toml
    #[error("could not find a `name` field in {0}")]
    NameNotFound(PathBuf),

    /// `cargo build` terminated with a non-zero exit status
    #[error("cargo build failed with {status:?}")]
    CargoBuild { status: ExitStatus },

    /// Was unable to determin Host or Host is unsupported 
    #[error("Could not determin host: {0}")]
    UnidentifiedHost (String),

    #[error(
        "target `{0}` is not installed.\n\
        Install it automatically with `--auto-install-target`\n\
        or manually with: rustup target add {0}"
    )]
    TargetNotFound(String),

    #[error("failed to install target `{target}` with status: {reason}")]
    TargetInstallFailed {
        target: String,
        reason: String,
    },

    #[error("failed to install the x86_64 GNU cross-linker: {reason}")]
    CrossLinkerInstallFailed { reason: String },

    ///Writing the zip archive failed
    #[error("zip error: {0}")]
    Zip(#[from] ZipError),

    ///Reading Toml failed
    #[error("Toml error: {0}")]
    Toml(#[from] toml::de::Error),

    /// The expected compiled binary was not found in target/release
    #[error("expected compiled binary not found at {0}")]
    BinaryNotFound(PathBuf),

    //The dynmaic link was unable to be verified due to a unknown / unsuported object or due to goblin failing to parse
    #[error["Unable to verify dynamic link: {0}"]]
    DynLinkVerificationFaild(String)
}

/// Convenience alias so functions can just write `Result<T>`.
pub type Result<T> = std::result::Result<T, SochaError>;
