mod cli;
mod config;
pub mod download;
pub mod fast_api;
pub mod latency;
pub mod output;
pub mod result;

use clap::Parser;

use crate::cli::Args;
use crate::config::Config;

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let config = Config::try_from(args)?;

    if config.verbose {
        eprintln!(
            "Config: duration={}s, connections={}, latency_samples={}, timeout={}s, json={}, simple={}, quiet={}, no_progress={}, api_url={}, user_agent={}",
            config.duration,
            config.connections,
            config.latency_samples,
            config.timeout,
            config.json,
            config.simple,
            config.quiet,
            config.no_progress,
            config.api_url,
            config.user_agent
        );
    }

    println!("fast-rs network test is not implemented yet");

    Ok(())
}
