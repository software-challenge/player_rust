use clap::Parser;
use socha_cli::{build, check_dyn_link, cliargs::CliArgs, resolve_bin_name, resolve_bin_path, strategy::{BuildStrategy, resolve_strategy}, zip_client};

fn main() {
    #[cfg(windows)]
    run_zig_linker_wrapper();

    let args = CliArgs::parse();

    let name = resolve_bin_name( &args.input)
        .unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        });

    println!("Found Project!");
    
    let strategy = match args.strategy {
        Some(s) => BuildStrategy::from_flag(&s),
        None => resolve_strategy(),
    }.unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
    });

    build(&args.input, strategy, &args.features, args.auto_install_target).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    let bin_path = resolve_bin_path(&strategy, &args.input, &name).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    if strategy == BuildStrategy::GnuDynamic && !check_dyn_link(&bin_path).unwrap_or_else(|e| {
        eprintln!("Could not verify that the client linked corectly: {:?}", e);
        false
    }) {
        eprintln!(r"Client did not link correctly, trying static link. 
It is recommended to use musl when linking statically, instead of gnc. 
Use --strategy musl-static to build with musl. You may need to install musl tooling.
        Debian / Ubuntu: sudo apt install musl-tools musl-dev
        Alpine: sudo apk add musl-dev gcc
        Fedora: sudo dnf install musl-gcc musl-devel
        Arch Linux: sudo pacman -S musl");
        build(&args.input, BuildStrategy::GnuStatic, &args.features, args.auto_install_target).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        });
    }

    println!("Build project!");

    zip_client(&args.output, &bin_path, name).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    println!("Done!");
}

#[cfg(windows)]
fn run_zig_linker_wrapper() {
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
    let mut command = std::process::Command::new(zig);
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

#[cfg(any(windows, test))]
fn zig_linker_args(
    args: impl Iterator<Item = std::ffi::OsString>,
) -> impl Iterator<Item = std::ffi::OsString> {
    // Zig's linker warns on rustc's legacy optimization flag, which downstream builds may deny.
    args.filter(|arg| arg != std::ffi::OsStr::new("-Wl,-O1"))
}

#[cfg(test)]
mod tests {
    use super::zig_linker_args;
    use std::ffi::OsString;

    #[test]
    fn removes_legacy_linker_optimization_flag_only() {
        let args = ["-Wl,-O1", "-o", "output"].map(OsString::from);

        assert_eq!(
            zig_linker_args(args.into_iter()).collect::<Vec<_>>(),
            ["-o", "output"].map(OsString::from)
        );
    }
}
