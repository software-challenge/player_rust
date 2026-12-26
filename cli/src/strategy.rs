use crate::error::{Result, SochaError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildStrategy {
    GnuDynamic,
    GnuStatic,
    MuslStatic,
}

impl BuildStrategy {
    pub fn target(&self) -> &'static str {
        match self {
            BuildStrategy::GnuDynamic | BuildStrategy::GnuStatic => "x86_64-unknown-linux-gnu",
            BuildStrategy::MuslStatic => "x86_64-unknown-linux-musl",
        }
    }
    /// RUSTFLAGS to set, if any.
    pub fn rustflags(&self) -> Option<&'static str> {
        match self {
            BuildStrategy::GnuStatic => Some("-C target-feature=+crt-static"),
            _ => None,
        }
    }

    pub fn from_flag(value: &str) -> Result<Self> {
        match value {
            "gnu-dynamic" | "gnu" => Ok(Self::GnuDynamic),
            "gnu-static"  | "static" => Ok(Self::GnuStatic),
            "musl-static" | "musl"  => Ok(Self::MuslStatic),
            other => Err(SochaError::UnidentifiedHost(format!("invalid strategy `{other}`"))),
        }
    }
}

pub fn resolve_strategy() -> Result<BuildStrategy> {
    let rustc_out = std::process::Command::new("rustc")
        .arg("-vV")
        .output()?;

    let stdout = String::from_utf8_lossy(&rustc_out.stdout);

    let mut host = None;

    for line in stdout.lines() {
        if let Some(h) = line.strip_prefix("host: ") {
            host = Some(h);
            break;
        }
    }

    host.map(resolve_strategy_for_host)
        .unwrap_or_else(|| Err(SochaError::UnidentifiedHost("None".to_string())))
}

fn resolve_strategy_for_host(host: &str) -> Result<BuildStrategy> {
    if host.ends_with("gnu")
        || ((host.starts_with("x86_64-") || host.starts_with("aarch64-"))
            && host.contains("windows"))
    {
        Ok(BuildStrategy::GnuDynamic)
    } else if host.ends_with("musl") {
        Ok(BuildStrategy::MuslStatic)
    } else {
        Err(SochaError::UnidentifiedHost(host.to_string()))
    }
}

pub fn is_target_installed(strategy: BuildStrategy) -> Result<bool> {
    let rustc_out = std::process::Command::new("rustup")
        .arg("show")
        .output()?;

    let stdout = String::from_utf8_lossy(&rustc_out.stdout);

    Ok(stdout.contains(strategy.target()))
}

#[cfg(test)]
mod tests {
    use super::{resolve_strategy_for_host, BuildStrategy};

    #[test]
    fn targets_remain_x86_64_on_all_hosts() {
        assert_eq!(
            BuildStrategy::GnuDynamic.target(),
            "x86_64-unknown-linux-gnu"
        );
        assert_eq!(
            BuildStrategy::GnuStatic.target(),
            "x86_64-unknown-linux-gnu"
        );
        assert_eq!(
            BuildStrategy::MuslStatic.target(),
            "x86_64-unknown-linux-musl"
        );
    }

    #[test]
    fn windows_x86_64_defaults_to_gnu_linux_output() {
        assert_eq!(
            resolve_strategy_for_host("x86_64-pc-windows-msvc").unwrap(),
            BuildStrategy::GnuDynamic
        );
    }

    #[test]
    fn windows_arm64_defaults_to_gnu_linux_output() {
        assert_eq!(
            resolve_strategy_for_host("aarch64-pc-windows-msvc").unwrap(),
            BuildStrategy::GnuDynamic
        );
    }
}
