use std::path::PathBuf;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None, )]
pub struct CliArgs {
    /// Path to the root directory of the client project
    #[arg(short, long, default_value = ".")]
    pub input: PathBuf,

    /// Directory/file the client will be written to
    #[arg(short, long, default_value = ".")]
    pub output: PathBuf,

    /// Features parsed onto cargo's features flag:
    /// <https://doc.rust-lang.org/cargo/reference/features.html#command-line-feature-options>
    #[arg(short, long)]
    pub features: Option<String>,

    /// Force a specific build strategy, skipping host auto-detection:
    /// "gnu-dynamic" | "gnu-static" | "musl-static"
    #[arg(short, long, value_name = "STRATEGY")]
    pub strategy: Option<String>,

    /// Automatically install the target and required cross-toolchain if missing.
    ///
    /// If installed targets cannot be determined, also try installing the selected target.
    /// On Linux ARM64, installing the GNU cross-linker uses apt-get and may require sudo.
    /// On Windows x86_64/ARM64, Zig is downloaded to the per-user cache.
    #[arg(long)]
    pub auto_install_target: bool,
}