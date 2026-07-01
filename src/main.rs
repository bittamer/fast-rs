mod cli;
mod config;
pub mod download;
pub mod fast_api;
pub mod history;
mod history_output;
pub mod latency;
mod live_ui;
pub mod output;
pub mod result;
pub mod upload;

use std::{io::IsTerminal, time::Duration};

use anyhow::Context;
use chrono::Utc;
use clap::Parser;

use crate::cli::{Args, Command, HistoryCommand};
use crate::config::Config;
use crate::download::TransferProgress;
use crate::live_ui::TransferDirection;
use crate::output::OutputFormat;
use crate::result::{LatencySummary, RESULT_SCHEMA_VERSION, TestResult, ThroughputResult};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let config = Config::try_from(args)?;
    let request_timeout = Duration::from_secs(config.timeout);

    if let Some(command) = config.command.clone() {
        return run_command(&config, command);
    }

    let use_live_progress = live_ui::should_use_live_progress(
        config.json,
        config.simple,
        config.quiet,
        config.no_progress,
    );
    let mut status_line = live_ui::StatusLine::new(use_live_progress);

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

    status_line.write("finding server")?;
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
    status_line.write("measuring latency")?;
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
    let transfer_duration = Duration::from_secs(config.duration);
    let loaded_latency_interval = Duration::from_millis(config.loaded_latency_interval);

    let (download_result, loaded_download_latency) = if config.no_download {
        (None, None)
    } else if config.loaded_latency {
        if config.verbose {
            eprintln!("Measuring loaded latency during download");
        }
        let download_progress = TransferProgress::new();
        let (download_result, loaded_latency_result) = tokio::join!(
            live_ui::watch_transfer(
                use_live_progress,
                TransferDirection::Download,
                download_progress.clone(),
                transfer_duration,
                download::measure_download_with_progress(
                    &client,
                    &targets,
                    config.connections,
                    transfer_duration,
                    download_progress,
                ),
            ),
            latency::measure_latency_for_duration(
                &client,
                primary_target,
                loaded_latency_interval,
                transfer_duration,
                request_timeout,
                latency::LatencyProbe::ZeroBytePost,
            )
        );

        (
            Some(download_result.context("download test failed")?),
            Some(loaded_latency_result.context("loaded download latency test failed")?),
        )
    } else {
        let download_progress = TransferProgress::new();
        (
            Some(
                live_ui::watch_transfer(
                    use_live_progress,
                    TransferDirection::Download,
                    download_progress.clone(),
                    transfer_duration,
                    download::measure_download_with_progress(
                        &client,
                        &targets,
                        config.connections,
                        transfer_duration,
                        download_progress,
                    ),
                )
                .await
                .context("download test failed")?,
            ),
            None,
        )
    };

    if config.verbose && config.upload {
        eprintln!(
            "Measuring upload speed for {} second(s) across {} connection(s)",
            config.duration, config.connections
        );
    }
    let (upload_result, loaded_upload_latency) = if config.upload && config.loaded_latency {
        if config.verbose {
            eprintln!("Measuring loaded latency during upload");
        }
        let upload_progress = TransferProgress::new();
        let (upload_result, loaded_latency_result) = tokio::join!(
            live_ui::watch_transfer(
                use_live_progress,
                TransferDirection::Upload,
                upload_progress.clone(),
                transfer_duration,
                upload::measure_upload_with_progress(
                    &client,
                    &targets,
                    config.connections,
                    transfer_duration,
                    upload_progress,
                ),
            ),
            latency::measure_latency_for_duration(
                &client,
                primary_target,
                loaded_latency_interval,
                transfer_duration,
                request_timeout,
                latency::LatencyProbe::ZeroBytePost,
            )
        );

        (
            Some(upload_result.context("upload test failed")?),
            Some(loaded_latency_result.context("loaded upload latency test failed")?),
        )
    } else if config.upload {
        let upload_progress = TransferProgress::new();
        (
            Some(
                live_ui::watch_transfer(
                    use_live_progress,
                    TransferDirection::Upload,
                    upload_progress.clone(),
                    transfer_duration,
                    upload::measure_upload_with_progress(
                        &client,
                        &targets,
                        config.connections,
                        transfer_duration,
                        upload_progress,
                    ),
                )
                .await
                .context("upload test failed")?,
            ),
            None,
        )
    } else {
        (None, None)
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
        unloaded_latency: Some(latency_summary(latency_result)),
        loaded_download_latency: loaded_download_latency.map(latency_summary),
        loaded_upload_latency: loaded_upload_latency.map(latency_summary),
        server_count: targets.len(),
        server_host: primary_target.host.clone(),
    };

    status_line.clear()?;
    let rendered = render_result(&result, &config)?;

    if config.history {
        let history_path = history_path(&config)?;
        history::append_result(&history_path, &result)?;
        if config.verbose {
            eprintln!("Saved result to {}", history_path.display());
        }
    }

    print!("{rendered}");

    Ok(())
}

fn run_command(config: &Config, command: Command) -> anyhow::Result<()> {
    match command {
        Command::History { command } => run_history_command(config, command),
    }
}

fn run_history_command(config: &Config, command: HistoryCommand) -> anyhow::Result<()> {
    let path = history_path(config)?;

    match command {
        HistoryCommand::List { json } => {
            let results = history::read_results(&path)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&results)?);
            } else if results.is_empty() {
                println!("{}", history_output::EMPTY_HISTORY_MESSAGE);
            } else {
                print!("{}", history_output::render_list(&results));
            }
        }
        HistoryCommand::Latest { json } => {
            let Some(result) = history::latest_result(&path)? else {
                if json {
                    println!("null");
                } else {
                    println!("{}", history_output::EMPTY_HISTORY_MESSAGE);
                }
                return Ok(());
            };

            if json {
                print!("{}", output::render_json(&result)?);
            } else {
                print!("{}", output::render_text(&result));
            }
        }
        HistoryCommand::Clear { yes } => {
            history::require_clear_confirmation(yes)?;
            history::clear_history(&path)?;
            println!("Cleared history: {}", path.display());
        }
        HistoryCommand::Path => {
            println!("{}", path.display());
        }
    }

    Ok(())
}

fn history_path(config: &Config) -> anyhow::Result<std::path::PathBuf> {
    match &config.history_path {
        Some(path) => Ok(path.clone()),
        None => history::default_history_path(),
    }
}

fn latency_summary(result: latency::LatencyResult) -> LatencySummary {
    LatencySummary {
        latency_ms: result.latency_ms,
        jitter_ms: result.jitter_ms,
        samples: result.samples,
        attempted_samples: result.attempted_samples,
        failed_samples: result.failed_samples,
    }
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

fn render_result(result: &TestResult, config: &Config) -> anyhow::Result<String> {
    if !config.json && !config.simple && std::io::stdout().is_terminal() {
        Ok(output::render_text_colored(result))
    } else {
        output::render(result, output_format(config))
    }
}
