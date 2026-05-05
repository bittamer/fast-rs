mod cli;
mod config;
pub mod download;
pub mod fast_api;
pub mod latency;
pub mod output;
pub mod result;
pub mod upload;

use std::time::Duration;

use anyhow::{Context, bail};
use chrono::Utc;
use clap::Parser;

use crate::cli::Args;
use crate::config::Config;
use crate::output::OutputFormat;
use crate::result::{LatencySummary, RESULT_SCHEMA_VERSION, TestResult, ThroughputResult};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let config = Config::try_from(args)?;
    let request_timeout = Duration::from_secs(config.timeout);

    if config.command.is_some() {
        bail!("history subcommands are not implemented yet");
    }

    if config.loaded_latency {
        bail!("loaded latency is not implemented yet");
    }

    if config.history {
        bail!("persistent history is not implemented yet");
    }

    if config.verbose {
        eprintln!(
            "Config: duration={}s, connections={}, latency_samples={}, timeout={}s, loaded_latency_interval={}ms, json={}, simple={}, quiet={}, no_progress={}, upload={}, no_download={}, loaded_latency={}, history={}, history_path={}, api_url={}, user_agent={}",
            config.duration,
            config.connections,
            config.latency_samples,
            config.timeout,
            config.loaded_latency_interval,
            config.json,
            config.simple,
            config.quiet,
            config.no_progress,
            config.upload,
            config.no_download,
            config.loaded_latency,
            config.history,
            config
                .history_path
                .as_deref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "none".to_owned()),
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
        if !config.no_download {
            eprintln!(
                "Measuring download speed for {} second(s) across {} connection(s)",
                config.duration, config.connections
            );
        }
    }
    let download_result = if config.no_download {
        None
    } else {
        Some(
            download::measure_download(
                &client,
                &targets,
                config.connections,
                Duration::from_secs(config.duration),
            )
            .await
            .context("download test failed")?,
        )
    };

    if config.verbose && config.upload {
        eprintln!(
            "Measuring upload speed for {} second(s) across {} connection(s)",
            config.duration, config.connections
        );
    }
    let upload_result = if config.upload {
        Some(
            upload::measure_upload(
                &client,
                &targets,
                config.connections,
                Duration::from_secs(config.duration),
            )
            .await
            .context("upload test failed")?,
        )
    } else {
        None
    };

    let result = TestResult {
        schema_version: RESULT_SCHEMA_VERSION,
        timestamp: Utc::now(),
        download: download_result.map(|result| ThroughputResult {
            mbps: result.mbps,
            bytes: result.bytes_downloaded,
            duration_seconds: result.duration_seconds,
            connections: config.connections,
        }),
        upload: upload_result.map(|result| ThroughputResult {
            mbps: result.mbps,
            bytes: result.bytes_uploaded,
            duration_seconds: result.duration_seconds,
            connections: config.connections,
        }),
        unloaded_latency: Some(LatencySummary {
            latency_ms: latency_result.latency_ms,
            jitter_ms: latency_result.jitter_ms,
            samples: latency_result.samples,
            attempted_samples: latency_result.attempted_samples,
            failed_samples: latency_result.failed_samples,
        }),
        loaded_download_latency: None,
        loaded_upload_latency: None,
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
