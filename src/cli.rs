use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::config::{
    DEFAULT_CONNECTIONS, DEFAULT_DURATION_SECONDS, DEFAULT_LATENCY_SAMPLES,
    DEFAULT_LOADED_LATENCY_INTERVAL_MS, DEFAULT_TIMEOUT_SECONDS, DEFAULT_USER_AGENT,
};
use crate::fast_api::DEFAULT_API_URL;

#[derive(Debug, Parser)]
#[command(
    author,
    version,
    about = "Measure internet connection quality using Fast.com-style infrastructure"
)]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Download test duration in seconds
    #[arg(long, default_value_t = DEFAULT_DURATION_SECONDS, value_name = "SECONDS")]
    pub duration: u64,

    /// Number of concurrent download streams
    #[arg(long, default_value_t = DEFAULT_CONNECTIONS, value_name = "N")]
    pub connections: usize,

    /// Number of latency samples to collect
    #[arg(long, default_value_t = DEFAULT_LATENCY_SAMPLES, value_name = "N")]
    pub latency_samples: usize,

    /// HTTP request timeout in seconds
    #[arg(long, default_value_t = DEFAULT_TIMEOUT_SECONDS, value_name = "SECONDS")]
    pub timeout: u64,

    /// Emit machine-readable JSON
    #[arg(long)]
    pub json: bool,

    /// Print only the download Mbps value
    #[arg(long)]
    pub simple: bool,

    /// Suppress progress and extra text
    #[arg(long)]
    pub quiet: bool,

    /// Show diagnostic details
    #[arg(long)]
    pub verbose: bool,

    /// Disable live TTY progress updates
    #[arg(long)]
    pub no_progress: bool,

    /// Also run upload speed test
    #[arg(long)]
    pub upload: bool,

    /// Skip download speed test
    #[arg(long)]
    pub no_download: bool,

    /// Measure latency while transfer load is active
    #[arg(long)]
    pub loaded_latency: bool,

    /// Interval between loaded latency samples in milliseconds
    #[arg(
        long,
        default_value_t = DEFAULT_LOADED_LATENCY_INTERVAL_MS,
        value_name = "MS"
    )]
    pub loaded_latency_interval: u64,

    /// Save successful test result to history
    #[arg(long)]
    pub history: bool,

    /// Override history file path
    #[arg(long, global = true, value_name = "PATH")]
    pub history_path: Option<PathBuf>,

    /// Override Fast.com speedtest API URL
    #[arg(long, default_value = DEFAULT_API_URL, value_name = "URL")]
    pub api_url: String,

    /// Override HTTP User-Agent
    #[arg(long, default_value = DEFAULT_USER_AGENT, value_name = "STRING")]
    pub user_agent: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Inspect or manage saved test history
    History {
        #[command(subcommand)]
        command: HistoryCommand,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum HistoryCommand {
    /// List saved test results
    List {
        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Print the latest saved test result
    Latest {
        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Clear saved test history
    Clear {
        /// Confirm history deletion
        #[arg(long)]
        yes: bool,
    },

    /// Print the resolved history path
    Path,
}
