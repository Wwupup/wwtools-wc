use clap::{Arg, Command};
use std::path::Path;
use wc::{process_directory, process_file};

fn main() {
    let mut cmd = Command::new("wc")
        .about("Rebuild text files: create temp file → copy content → remove old file → rename temp file")
        .version("0.1.0")
        .arg(
            Arg::new("path")
                .help("File path or directory path")
                .required(true)
                .index(1),
        )
        .arg(
            Arg::new("suffix")
                .help("Filename suffix (only used in batch processing)")
                .index(2),
        )
        .arg(
            Arg::new("recursive")
                .short('r')
                .long("recursive")
                .help("Recursively process subdirectories (only used in batch processing)")
                .action(clap::ArgAction::SetTrue),
        );

    let matches = match cmd.clone().try_get_matches() {
        Ok(m) => m,
        Err(e) => {
            // If it's a help or version request, let clap handle it normally
            if e.kind() == clap::error::ErrorKind::DisplayHelp || 
               e.kind() == clap::error::ErrorKind::DisplayVersion {
                e.exit();
            }
            // For other errors, show help instead of error message
            cmd.print_help().unwrap();
            std::process::exit(1);
        }
    };

    let path_str = matches.get_one::<String>("path").unwrap();
    let path = Path::new(path_str);
    let suffix = matches.get_one::<String>("suffix").map(|s| s.as_str());
    let recursive = matches.get_flag("recursive");

    if path.is_file() {
        // Single file processing mode
        match process_file(path) {
            Ok(_) => println!("Successfully processed file: {}", path.display()),
            Err(e) => eprintln!("Failed to process file {}: {}", path.display(), e),
        }
    } else if path.is_dir() {
        // Batch processing mode
        match process_directory(path, suffix, recursive) {
            Ok(_) => println!("Batch processing completed"),
            Err(e) => eprintln!("Batch processing failed: {}", e),
        }
    } else {
        cmd.print_help().unwrap();
        std::process::exit(1);
    }
}
