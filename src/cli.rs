use clap::Parser;

#[derive(Debug, Parser)]
#[command(
    author,
    version,
    about = "Measure internet connection quality using Fast.com-style infrastructure"
)]
pub struct Args {
    /// Download test duration in seconds
    #[arg(long, default_value_t = 10)]
    pub duration: u64,

    /// Number of concurrent download streams
    #[arg(long, default_value_t = 8)]
    pub connections: usize,

    /// Number of latency samples to collect
    #[arg(long, default_value_t = 10)]
    pub latency_samples: usize,

    /// HTTP request timeout in seconds
    #[arg(long, default_value_t = 10)]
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
    #[arg(long)]
    pub api_url: Option<String>,

    /// Override HTTP User-Agent
    #[arg(long)]
    pub user_agent: Option<String>,
}
