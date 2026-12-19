//! socha-cli — build and package Rust Software Challenge clients.

pub mod build;
pub mod cliargs;
pub mod error;
pub mod linker;
pub mod strategy;
pub mod verify;

pub use build::{build, resolve_bin_name, resolve_bin_path, zip_client};
pub use verify::check_dyn_link;
