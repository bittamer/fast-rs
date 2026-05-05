mod cli;
mod config;
pub mod download;
pub mod fast_api;
pub mod latency;
pub mod output;
pub mod result;

use std::time::Duration;

use anyhow::Context;
use clap::Parser;

use crate::cli::Args;
use crate::config::Config;
use crate::output::OutputFormat;
use crate::result::TestResult;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let config = Config::try_from(args)?;
    let request_timeout = Duration::from_secs(config.timeout);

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

    let client = reqwest::Client::builder()
        .user_agent(config.user_agent.clone())
        .connect_timeout(request_timeout)
        .build()
        .context("failed to build HTTP client")?;

    if config.verbose {
        eprintln!("Discovering Fast.com speedtest targets");
    }
    let targets = tokio::time::timeout(
        request_timeout,
        fast_api::discover_targets(&client, &config.api_url),
    )
    .await
    .context("Fast.com speedtest target discovery timed out")?
    .context("Fast.com speedtest target discovery failed")?;

    let primary_target = targets
        .first()
        .context("no speedtest targets available after discovery")?;

    if config.verbose {
        eprintln!(
            "Discovered {} target(s); primary server: {}",
            targets.len(),
            primary_target.host.as_deref().unwrap_or("unknown")
        );
        eprintln!("Measuring unloaded latency");
    }
    let latency_result = latency::measure_latency(
        &client,
        primary_target,
        config.latency_samples,
        request_timeout,
    )
    .await
    .context("latency test failed")?;

    if config.verbose {
        if latency_result.failed_samples > 0 {
            eprintln!(
                "Latency samples: {} succeeded, {} failed",
                latency_result.samples.len(),
                latency_result.failed_samples
            );
        }
        eprintln!(
            "Measuring download speed for {} second(s) across {} connection(s)",
            config.duration, config.connections
        );
    }
    let download_result = download::measure_download(
        &client,
        &targets,
        config.connections,
        Duration::from_secs(config.duration),
    )
    .await
    .context("download test failed")?;

    let result = TestResult {
        download_mbps: download_result.mbps,
        latency_ms: latency_result.latency_ms,
        jitter_ms: latency_result.jitter_ms,
        bytes_downloaded: download_result.bytes_downloaded,
        duration_seconds: download_result.duration_seconds,
        connections: config.connections,
        latency_samples: latency_result.samples,
        server_count: targets.len(),
        server_host: primary_target.host.clone(),
    };

    let rendered = output::render(&result, output_format(&config))?;
    print!("{rendered}");

    Ok(())
}

fn output_format(config: &Config) -> OutputFormat {
    if config.simple {
        OutputFormat::Simple
    } else if config.json {
        OutputFormat::Json
    } else {
        OutputFormat::Text
    }
}
