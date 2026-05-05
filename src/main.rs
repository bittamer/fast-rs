mod cli;
mod config;
mod download;
mod fast_api;
mod latency;
mod output;
mod result;

use clap::Parser;

use crate::cli::Args;

fn main() {
    let _args = Args::parse();

    println!("fast-rs network test is not implemented yet");
}
