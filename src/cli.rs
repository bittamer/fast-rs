use clap::Parser;

use crate::config::{
    DEFAULT_CONNECTIONS, DEFAULT_DURATION_SECONDS, DEFAULT_LATENCY_SAMPLES,
    DEFAULT_TIMEOUT_SECONDS, DEFAULT_USER_AGENT,
};
use crate::fast_api::DEFAULT_API_URL;

#[derive(Debug, Parser)]
#[command(
    author,
    version,
    about = "Measure internet connection quality using Fast.com-style infrastructure"
)]
pub struct Args {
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

    /// Override Fast.com speedtest API URL
    #[arg(long, default_value = DEFAULT_API_URL, value_name = "URL")]
    pub api_url: String,

    /// Override HTTP User-Agent
    #[arg(long, default_value = DEFAULT_USER_AGENT, value_name = "STRING")]
    pub user_agent: String,
}
