use clap::Parser;
use socha_cli::{build, check_dyn_link, cliargs::CliArgs, resolve_bin_name, resolve_bin_path, strategy::{BuildStrategy, resolve_strategy}, zip_client};

fn main() {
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
