use clap::Parser;
use socha_cli::{
    build, check_dyn_link, cliargs::CliArgs, resolve_bin_name, resolve_bin_path,
    strategy::{resolve_strategy, BuildStrategy}, zip_client,
};
use socha_cli::error::Result;

fn main() {
    // When invoked as `socha-cli-linker.exe`, act as the Zig-based linker
    // instead of running the CLI.
    #[cfg(windows)]
    socha_cli::linker::windows::run_linker_wrapper_if_needed();

    let args = CliArgs::parse();

    let name = unwrap_or_exit(resolve_bin_name(&args.input));

    println!("Found Project!");

    let strategy = unwrap_or_exit(match args.strategy {
        Some(s) => BuildStrategy::from_flag(&s),
        None => resolve_strategy(),
    });

    unwrap_or_exit(build(&args.input, strategy, &args.features, args.auto_install_target));

    let bin_path = unwrap_or_exit(resolve_bin_path(&strategy, &args.input, &name));

    if strategy == BuildStrategy::GnuDynamic
        && !check_dyn_link(&bin_path).unwrap_or_else(|e| {
            eprintln!("Could not verify that the client linked corectly: {e:?}");
            false
        })
    {
        eprintln!(r"Client did not link correctly, trying static link. 
It is recommended to use musl when linking statically, instead of gnc. 
Use --strategy musl-static to build with musl. You may need to install musl tooling.
        Debian / Ubuntu: sudo apt install musl-tools musl-dev
        Alpine: sudo apk add musl-dev gcc
        Fedora: sudo dnf install musl-gcc musl-devel
        Arch Linux: sudo pacman -S musl");
        unwrap_or_exit(build(
            &args.input,
            BuildStrategy::GnuStatic,
            &args.features,
            args.auto_install_target,
        ));
    }

    println!("Build project!");

    unwrap_or_exit(zip_client(&args.output, &bin_path, name));

    println!("Done!");
}

/// Unwraps `result`, printing the error and exiting on failure.
fn unwrap_or_exit<T>(result: Result<T>) -> T {
    match result {
        Ok(value) => value,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
