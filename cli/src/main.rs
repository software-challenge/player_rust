use std::fs::{metadata, symlink_metadata};

use clap::Parser;
use socha_cli::{build, cliargs::CliArgs, resolve_bin_path, resolve_bin_name, strategy::{BuildStrategy, resolve_strategy}, zip_client};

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

    build(&args.input, strategy, args.features, args.auto_install_target).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    let bin_path = resolve_bin_path(&strategy, &args.input, &name).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    if strategy == BuildStrategy::GnuDynamic {

        match symlink_metadata(&bin_path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                println!("It is a symlink.");
                if let Ok(target_meta) = metadata(&bin_path) {
                    println!("Symlink target exists: {:?}", target_meta);
                } else {
                    println!("Broken symlink.");
                }
            } else {
                println!("It is not a symlink.");
            }
        }
        Err(e) => {
            eprintln!("Cannot access path: {}", e);
        }
    }
    }

    println!("Build project!");

    zip_client(&args.output, &bin_path, name).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    println!("Done!");
}
