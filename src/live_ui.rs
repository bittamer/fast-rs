use std::future::Future;
use std::io::{self, IsTerminal, Write};
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::time::{Instant, MissedTickBehavior};

use crate::download::{TransferProgress, calculate_mbps};
use crate::output::ui;

const TICK_INTERVAL: Duration = Duration::from_millis(100);
const SPARKLINE_WIDTH: usize = 20;
const BOLD_ANSI: &str = "\x1b[1m";
const CLEAR_LINE: &str = "\r\x1b[2K";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferDirection {
    Download,
    Upload,
}

impl TransferDirection {
    fn label(self) -> &'static str {
        match self {
            Self::Download => "down",
            Self::Upload => "up",
        }
    }
}

pub fn should_use_live_progress(json: bool, simple: bool, quiet: bool, no_progress: bool) -> bool {
    should_use_live_progress_for_streams(
        json,
        simple,
        quiet,
        no_progress,
        io::stdout().is_terminal(),
        io::stderr().is_terminal(),
    )
}

fn should_use_live_progress_for_streams(
    json: bool,
    simple: bool,
    quiet: bool,
    no_progress: bool,
    stdout_is_terminal: bool,
    stderr_is_terminal: bool,
) -> bool {
    !json && !simple && !quiet && !no_progress && stdout_is_terminal && stderr_is_terminal
}

#[derive(Debug)]
pub struct StatusLine {
    enabled: bool,
    needs_clear: bool,
}

impl StatusLine {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            needs_clear: false,
        }
    }

    pub fn write(&mut self, label: &str) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }

        let mut stderr = io::stderr().lock();
        write!(stderr, "{CLEAR_LINE}  {}", muted(label))?;
        stderr.flush().context("failed to flush terminal status")?;
        self.needs_clear = true;
        Ok(())
    }

    pub fn clear(&mut self) -> Result<()> {
        if !self.enabled || !self.needs_clear {
            return Ok(());
        }

        clear_terminal_line()?;
        self.needs_clear = false;
        Ok(())
    }
}

impl Drop for StatusLine {
    fn drop(&mut self) {
        if self.enabled && self.needs_clear {
            let _ = clear_terminal_line();
        }
    }
}

pub async fn watch_transfer<F, T>(
    enabled: bool,
    direction: TransferDirection,
    progress: TransferProgress,
    duration: Duration,
    future: F,
) -> Result<T>
where
    F: Future<Output = Result<T>>,
{
    if !enabled {
        return future.await;
    }

    let mut renderer = TransferRenderer::new(direction, progress, duration);
    let mut interval = tokio::time::interval_at(Instant::now() + TICK_INTERVAL, TICK_INTERVAL);
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
    tokio::pin!(future);

    loop {
        tokio::select! {
            result = &mut future => {
                renderer.clear()?;
                return result;
            }
            _ = interval.tick() => renderer.render()?,
        }
    }
}

fn clear_terminal_line() -> Result<()> {
    let mut stderr = io::stderr().lock();
    write!(stderr, "{CLEAR_LINE}")?;
    stderr.flush().context("failed to clear terminal status")?;
    Ok(())
}

struct TransferRenderer {
    direction: TransferDirection,
    progress: TransferProgress,
    started: Instant,
    duration: Duration,
    speeds: Vec<f64>,
    peak_mbps: f64,
}

impl TransferRenderer {
    fn new(direction: TransferDirection, progress: TransferProgress, duration: Duration) -> Self {
        Self {
            direction,
            progress,
            started: Instant::now(),
            duration,
            speeds: Vec::new(),
            peak_mbps: 0.0,
        }
    }

    fn render(&mut self) -> Result<()> {
        let elapsed = self.started.elapsed().min(self.duration);
        let elapsed_seconds = elapsed.as_secs_f64();
        let mbps = calculate_mbps(self.progress.bytes_transferred(), elapsed_seconds);
        self.peak_mbps = self.peak_mbps.max(mbps);
        self.speeds.push(mbps);

        let line = render_transfer_line(self.direction, mbps, self.peak_mbps, &self.speeds);
        let mut stderr = io::stderr().lock();
        write!(stderr, "{CLEAR_LINE}{line}")?;
        stderr.flush().context("failed to flush live progress")?;
        Ok(())
    }

    fn clear(&mut self) -> Result<()> {
        let mut stderr = io::stderr().lock();
        write!(stderr, "{CLEAR_LINE}")?;
        stderr.flush().context("failed to clear live progress")?;
        Ok(())
    }
}

fn render_transfer_line(
    direction: TransferDirection,
    mbps: f64,
    peak_mbps: f64,
    speeds: &[f64],
) -> String {
    let speed = ui::fixed_width_speed(mbps);
    let sparkline = ui::braille_sparkline(speeds, SPARKLINE_WIDTH);
    let peak = ui::fixed_width_speed(peak_mbps);

    format!(
        "  {label:<4} {speed_value} {unit}  {sparkline}  {peak_label}",
        label = direction.label(),
        speed_value = format!("{BOLD_ANSI}{}{reset}", speed.value, reset = ui::RESET_ANSI),
        unit = muted(speed.unit.label()),
        sparkline = format!("{}{sparkline}{}", ui::MINT_ANSI, ui::RESET_ANSI),
        peak_label = muted(&format!("peak {}", peak.value.trim())),
    )
}

fn muted(value: &str) -> String {
    format!("{}{}{}", ui::MUTED_ANSI, value, ui::RESET_ANSI)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_progress_mode_respects_script_safe_flags() {
        assert!(!should_use_live_progress_for_streams(
            true, false, false, false, true, true
        ));
        assert!(!should_use_live_progress_for_streams(
            false, true, false, false, true, true
        ));
        assert!(!should_use_live_progress_for_streams(
            false, false, true, false, true, true
        ));
        assert!(!should_use_live_progress_for_streams(
            false, false, false, true, true, true
        ));
    }

    #[test]
    fn live_progress_requires_both_output_streams_to_be_terminals() {
        assert!(should_use_live_progress_for_streams(
            false, false, false, false, true, true
        ));
        assert!(!should_use_live_progress_for_streams(
            false, false, false, false, false, true
        ));
        assert!(!should_use_live_progress_for_streams(
            false, false, false, false, true, false
        ));
    }

    #[test]
    fn transfer_line_includes_direction_speed_sparkline_and_peak() {
        let line = render_transfer_line(
            TransferDirection::Download,
            418.7,
            472.2,
            &[100.0, 250.0, 418.7],
        );

        assert!(line.contains("down"));
        assert!(line.contains("418.7"));
        assert!(line.contains("Mbps"));
        assert!(line.contains("peak 472.2"));
        assert!(line.contains(ui::MINT_ANSI));
    }
}
