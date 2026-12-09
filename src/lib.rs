pub mod bump;
pub mod cast;
pub mod finders;
pub mod git;
pub mod hooks;
pub mod loader;
pub mod schema;
pub mod tui;
pub mod version;

#[cfg(feature = "python")]
mod python;

use std::ffi::OsString;

use bump::bump_version;
use clap::{Parser, Subcommand};
use loader::load_config;

#[derive(Parser)]
#[command(name = "bver")]
#[command(about = "A version management tool")]
#[command(version)]
#[command(arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show current version
    Current,
    /// Show full config
    Config,
    /// Bump version
    Bump {
        /// Version component (major, minor, patch) or explicit version (e.g. 1.2.3)
        #[arg(default_value = "patch")]
        target: String,

        /// Force git operations (tag, push)
        #[arg(short, long)]
        force: bool,

        /// Skip interactive TUI and apply all changes
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

pub fn run() -> i32 {
    exit_code(run_from(Cli::parse()))
}

pub fn run_from_args<I, T>(args: I) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    exit_code(run_from(Cli::parse_from(args)))
}

fn exit_code(result: Result<(), String>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Error: {error}");
            1
        }
    }
}

fn run_from(cli: Cli) -> Result<(), String> {
    let config = load_config().ok_or("No valid config found")?;
    match cli.command {
        Commands::Current => println!("{}", config.current_version.ok_or("No current_version found in config")?),
        Commands::Config => println!("{}", toml::to_string_pretty(&config).map_err(|e| e.to_string())?),
        Commands::Bump { target, force, yes } => bump_version(&config, &target, force, yes)?,
    }
    Ok(())
}
