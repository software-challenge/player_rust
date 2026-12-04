use clap::Parser;
use sochapkgr::{build, cliargs::CliArgs, resolve_bin_name, strategy::{BuildStrategy, resolve_strategy}, zip_client};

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

    println!("Found strategy: {:?}!", strategy);

    

    build(&args.input, strategy, args.features, args.auto_install_target).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    println!("Build project!");

    zip_client(&args.output, &args.input, name).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    println!("Done!");
}
