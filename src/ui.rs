use std::fmt;

use crate::result::TestResult;

pub const MINT_HEX: &str = "#2EF8BB";
pub const MINT_ANSI: &str = "\x1b[38;2;46;248;187m";
pub const BLUE_ANSI: &str = "\x1b[38;2;116;199;255m";
pub const PINK_ANSI: &str = "\x1b[38;2;255;120;190m";
pub const AMBER_ANSI: &str = "\x1b[38;2;255;205;95m";
pub const GREEN_ANSI: &str = "\x1b[38;2;120;245;160m";
pub const MUTED_ANSI: &str = "\x1b[2m";
pub const BOLD_ANSI: &str = "\x1b[1m";
pub const RESET_ANSI: &str = "\x1b[0m";

const DEFAULT_SPEED_WIDTH: usize = 6;
const BRAILLE_RAMP: [char; 9] = ['⠀', '⡀', '⣀', '⣄', '⣤', '⣦', '⣶', '⣷', '⣿'];
const BAR_FILLED: char = '█';
const BAR_EMPTY: char = '░';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedUnit {
    Mbps,
    Gbps,
}

impl SpeedUnit {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mbps => "Mbps",
            Self::Gbps => "Gbps",
        }
    }
}

impl fmt::Display for SpeedUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledSpeed {
    pub value: f64,
    pub unit: SpeedUnit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedWidthSpeed {
    pub value: String,
    pub unit: SpeedUnit,
}

impl fmt::Display for FixedWidthSpeed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.value, self.unit)
    }
}

pub fn scale_speed(mbps: f64) -> ScaledSpeed {
    if mbps.abs() >= 1_000.0 {
        ScaledSpeed {
            value: mbps / 1_000.0,
            unit: SpeedUnit::Gbps,
        }
    } else {
        ScaledSpeed {
            value: mbps,
            unit: SpeedUnit::Mbps,
        }
    }
}

pub fn fixed_width_speed(mbps: f64) -> FixedWidthSpeed {
    fixed_width_speed_with_width(mbps, DEFAULT_SPEED_WIDTH)
}

pub fn fixed_width_speed_with_width(mbps: f64, value_width: usize) -> FixedWidthSpeed {
    let speed = scale_speed(mbps);

    FixedWidthSpeed {
        value: format!("{:>value_width$.1}", speed.value),
        unit: speed.unit,
    }
}

pub fn format_fixed_width_speed(mbps: f64) -> String {
    fixed_width_speed(mbps).to_string()
}

pub fn braille_sparkline(values: &[f64], width: usize) -> String {
    if values.is_empty() || width == 0 {
        return String::new();
    }

    let sampled = sample_values(values, width);
    let min = sampled.iter().copied().fold(f64::INFINITY, f64::min);
    let max = sampled.iter().copied().fold(f64::NEG_INFINITY, f64::max);

    if !min.is_finite() || !max.is_finite() {
        return String::new();
    }

    sampled
        .iter()
        .map(|value| braille_for_value(*value, min, max))
        .collect()
}

pub fn bar_chart(value: f64, max: f64, width: usize) -> String {
    if width == 0 {
        return String::new();
    }

    if !value.is_finite() || !max.is_finite() || max <= 0.0 {
        return BAR_EMPTY.to_string().repeat(width);
    }

    let filled = ((value.max(0.0) / max) * width as f64).round() as usize;
    let filled = filled.clamp(0, width);

    format!(
        "{}{}",
        BAR_FILLED.to_string().repeat(filled),
        BAR_EMPTY.to_string().repeat(width - filled)
    )
}

pub fn compact_metric_line(
    label: &str,
    primary: impl fmt::Display,
    detail: Option<&str>,
    sparkline: Option<&str>,
) -> String {
    let mut line = format!("{label:<8} {primary}");

    if let Some(sparkline) = sparkline.filter(|value| !value.is_empty()) {
        line.push_str("  ");
        line.push_str(sparkline);
    }

    if let Some(detail) = detail {
        line.push_str("  ");
        line.push_str(&detail.to_string());
    }

    line
}

pub fn compact_summary_lines(result: &TestResult, sparkline_width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let max_transfer_mbps = max_transfer_mbps(result);

    if let Some(download) = &result.download {
        lines.push(compact_metric_line(
            "down",
            fixed_width_speed(download.mbps),
            None,
            Some(&bar_chart(
                download.mbps,
                max_transfer_mbps,
                sparkline_width,
            )),
        ));
    }

    if let Some(upload) = &result.upload {
        lines.push(compact_metric_line(
            "up",
            fixed_width_speed(upload.mbps),
            None,
            Some(&bar_chart(upload.mbps, max_transfer_mbps, sparkline_width)),
        ));
    }

    if let Some(latency) = &result.unloaded_latency {
        let sparkline = braille_sparkline(&latency.samples, sparkline_width);
        let detail = format!("jitter {:>4.1} ms", latency.jitter_ms);

        lines.push(compact_metric_line(
            "latency",
            format!("{:>6.1} ms", latency.latency_ms),
            Some(&detail),
            Some(&sparkline),
        ));
    }

    if let Some(latency) = &result.loaded_download_latency {
        lines.push(compact_metric_line(
            "down lat",
            format!("{:>6.1} ms", latency.latency_ms),
            Some(&format!("jitter {:>4.1} ms", latency.jitter_ms)),
            Some(&braille_sparkline(&latency.samples, sparkline_width)),
        ));
    }

    if let Some(latency) = &result.loaded_upload_latency {
        lines.push(compact_metric_line(
            "up lat",
            format!("{:>6.1} ms", latency.latency_ms),
            Some(&format!("jitter {:>4.1} ms", latency.jitter_ms)),
            Some(&braille_sparkline(&latency.samples, sparkline_width)),
        ));
    }

    lines.push(metadata_line(result));

    lines
}

pub fn compact_summary(result: &TestResult, sparkline_width: usize) -> String {
    let lines = compact_summary_lines(result, sparkline_width);

    if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    }
}

pub fn compact_summary_colored(result: &TestResult, sparkline_width: usize) -> String {
    let lines = compact_summary_lines_styled(result, sparkline_width);

    if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    }
}

fn compact_summary_lines_styled(result: &TestResult, sparkline_width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let max_transfer_mbps = max_transfer_mbps(result);

    if let Some(download) = &result.download {
        lines.push(styled_metric_line(
            "down",
            fixed_width_speed(download.mbps),
            None,
            Some(&bar_chart(
                download.mbps,
                max_transfer_mbps,
                sparkline_width,
            )),
            MINT_ANSI,
        ));
    }

    if let Some(upload) = &result.upload {
        lines.push(styled_metric_line(
            "up",
            fixed_width_speed(upload.mbps),
            None,
            Some(&bar_chart(upload.mbps, max_transfer_mbps, sparkline_width)),
            BLUE_ANSI,
        ));
    }

    if let Some(latency) = &result.unloaded_latency {
        let sparkline = braille_sparkline(&latency.samples, sparkline_width);
        let detail = format!("jitter {:>4.1} ms", latency.jitter_ms);

        lines.push(styled_metric_line(
            "latency",
            format!("{:>6.1} ms", latency.latency_ms),
            Some(&detail),
            Some(&sparkline),
            AMBER_ANSI,
        ));
    }

    if let Some(latency) = &result.loaded_download_latency {
        lines.push(styled_metric_line(
            "down lat",
            format!("{:>6.1} ms", latency.latency_ms),
            Some(&format!("jitter {:>4.1} ms", latency.jitter_ms)),
            Some(&braille_sparkline(&latency.samples, sparkline_width)),
            GREEN_ANSI,
        ));
    }

    if let Some(latency) = &result.loaded_upload_latency {
        lines.push(styled_metric_line(
            "up lat",
            format!("{:>6.1} ms", latency.latency_ms),
            Some(&format!("jitter {:>4.1} ms", latency.jitter_ms)),
            Some(&braille_sparkline(&latency.samples, sparkline_width)),
            PINK_ANSI,
        ));
    }

    lines.push(colorize(&metadata_line(result), MUTED_ANSI));

    lines
}

fn styled_metric_line(
    label: &str,
    primary: impl fmt::Display,
    detail: Option<&str>,
    sparkline: Option<&str>,
    accent: &str,
) -> String {
    let mut line = format!(
        "{} {}",
        colorize(&format!("{label:<8}"), accent),
        colorize(&primary.to_string(), BOLD_ANSI)
    );

    if let Some(sparkline) = sparkline.filter(|value| !value.is_empty()) {
        line.push_str("  ");
        line.push_str(&colorize(sparkline, accent));
    }

    if let Some(detail) = detail {
        line.push_str("  ");
        line.push_str(&colorize(detail, MUTED_ANSI));
    }

    line
}

fn colorize(value: &str, color: &str) -> String {
    format!("{color}{value}{RESET_ANSI}")
}

fn max_transfer_mbps(result: &TestResult) -> f64 {
    [result.download.as_ref(), result.upload.as_ref()]
        .into_iter()
        .flatten()
        .map(|throughput| throughput.mbps)
        .filter(|value| value.is_finite())
        .fold(0.0, f64::max)
}

fn sample_values(values: &[f64], width: usize) -> Vec<f64> {
    if values.len() == width {
        return values.iter().map(|value| finite_or_zero(*value)).collect();
    }

    if values.len() < width {
        return (0..width)
            .map(|index| {
                let source_index = nearest_source_index(index, width, values.len());
                finite_or_zero(values[source_index])
            })
            .collect();
    }

    (0..width)
        .map(|index| {
            let start = index * values.len() / width;
            let end = ((index + 1) * values.len()).div_ceil(width).max(start + 1);

            values[start..end.min(values.len())]
                .iter()
                .copied()
                .map(finite_or_zero)
                .fold(f64::NEG_INFINITY, f64::max)
        })
        .collect()
}

fn nearest_source_index(index: usize, width: usize, len: usize) -> usize {
    if width <= 1 || len <= 1 {
        0
    } else {
        (index * (len - 1) + (width - 1) / 2) / (width - 1)
    }
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn braille_for_value(value: f64, min: f64, max: f64) -> char {
    if (max - min).abs() < f64::EPSILON {
        return if max <= 0.0 {
            BRAILLE_RAMP[0]
        } else {
            BRAILLE_RAMP[BRAILLE_RAMP.len() - 1]
        };
    }

    let normalized = ((value - min) / (max - min)).clamp(0.0, 1.0);
    let level = (normalized * (BRAILLE_RAMP.len() - 1) as f64).round() as usize;

    BRAILLE_RAMP[level]
}

fn metadata_line(result: &TestResult) -> String {
    let server = result.server_host.as_deref().unwrap_or("unknown");

    format!(
        "server   {}  targets {}  {}",
        server,
        result.server_count,
        result.timestamp.to_rfc3339()
    )
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;
    use crate::result::{LatencySummary, RESULT_SCHEMA_VERSION, ThroughputResult};

    #[test]
    fn scales_speed_to_gbps_at_one_thousand_mbps() {
        assert_eq!(
            scale_speed(999.9),
            ScaledSpeed {
                value: 999.9,
                unit: SpeedUnit::Mbps,
            }
        );
        assert_eq!(
            scale_speed(1_250.0),
            ScaledSpeed {
                value: 1.25,
                unit: SpeedUnit::Gbps,
            }
        );
    }

    #[test]
    fn formats_fixed_width_speed_and_unit() {
        assert_eq!(format_fixed_width_speed(42.1), "  42.1 Mbps");
        assert_eq!(format_fixed_width_speed(1_250.0), "   1.2 Gbps");
    }

    #[test]
    fn sparkline_is_empty_for_empty_data_or_zero_width() {
        assert_eq!(braille_sparkline(&[], 8), "");
        assert_eq!(braille_sparkline(&[1.0, 2.0, 3.0], 0), "");
    }

    #[test]
    fn sparkline_uses_requested_width() {
        let sparkline = braille_sparkline(&[0.0, 10.0, 20.0, 30.0], 10);

        assert_eq!(sparkline.chars().count(), 10);
        assert!(sparkline.ends_with('⣿'));
    }

    #[test]
    fn bar_chart_uses_requested_width_and_relative_fill() {
        assert_eq!(bar_chart(50.0, 100.0, 8), "████░░░░");
        assert_eq!(bar_chart(100.0, 100.0, 8), "████████");
        assert_eq!(bar_chart(0.0, 0.0, 4), "░░░░");
    }

    #[test]
    fn builds_compact_summary_with_download_upload_and_latency() {
        let result = TestResult {
            schema_version: RESULT_SCHEMA_VERSION,
            timestamp: chrono::Utc
                .with_ymd_and_hms(2026, 5, 5, 10, 15, 30)
                .unwrap(),
            download: Some(ThroughputResult {
                mbps: 418.7,
                bytes: 523_375_000,
                duration_seconds: 10.0,
                connections: 8,
            }),
            upload: Some(ThroughputResult {
                mbps: 1_250.0,
                bytes: 1_562_500_000,
                duration_seconds: 10.0,
                connections: 8,
            }),
            unloaded_latency: Some(LatencySummary {
                latency_ms: 23.4,
                jitter_ms: 3.8,
                samples: vec![22.8, 23.9, 23.1],
                attempted_samples: 3,
                failed_samples: 0,
            }),
            loaded_download_latency: None,
            loaded_upload_latency: None,
            server_count: 3,
            server_host: Some("nrt20s12.netflix.com".to_owned()),
        };

        let lines = compact_summary_lines(&result, 4);

        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], "down      418.7 Mbps  █░░░");
        assert_eq!(lines[1], "up          1.2 Gbps  ████");
        assert!(lines[2].starts_with("latency    23.4 ms  "));
        assert!(lines[2].contains("jitter  3.8 ms"));
        assert_eq!(
            lines[3],
            "server   nrt20s12.netflix.com  targets 3  2026-05-05T10:15:30+00:00"
        );
    }

    #[test]
    fn builds_compact_summary_with_loaded_latency() {
        let mut result = TestResult {
            schema_version: RESULT_SCHEMA_VERSION,
            timestamp: chrono::Utc
                .with_ymd_and_hms(2026, 5, 5, 10, 15, 30)
                .unwrap(),
            download: None,
            upload: None,
            unloaded_latency: None,
            loaded_download_latency: Some(LatencySummary {
                latency_ms: 96.2,
                jitter_ms: 11.5,
                samples: vec![90.0, 100.0, 98.6],
                attempted_samples: 3,
                failed_samples: 0,
            }),
            loaded_upload_latency: None,
            server_count: 1,
            server_host: None,
        };

        let lines = compact_summary_lines(&result, 3);

        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("down lat"));
        assert!(lines[0].contains("96.2 ms"));
        assert!(lines[0].contains("jitter 11.5 ms"));
        assert!(lines[1].starts_with("server   unknown  targets 1"));

        result.loaded_upload_latency = result.loaded_download_latency.take();
        let lines = compact_summary_lines(&result, 3);

        assert!(lines[0].starts_with("up lat"));
        assert!(lines[0].contains("jitter 11.5 ms"));
    }

    #[test]
    fn colored_summary_styles_labels_values_and_charts() {
        let result = TestResult {
            schema_version: RESULT_SCHEMA_VERSION,
            timestamp: chrono::Utc
                .with_ymd_and_hms(2026, 5, 5, 10, 15, 30)
                .unwrap(),
            download: Some(ThroughputResult {
                mbps: 418.7,
                bytes: 523_375_000,
                duration_seconds: 10.0,
                connections: 8,
            }),
            upload: None,
            unloaded_latency: Some(LatencySummary {
                latency_ms: 23.4,
                jitter_ms: 3.8,
                samples: vec![22.8, 23.9, 23.1],
                attempted_samples: 3,
                failed_samples: 0,
            }),
            loaded_download_latency: None,
            loaded_upload_latency: None,
            server_count: 3,
            server_host: Some("nrt20s12.netflix.com".to_owned()),
        };

        let output = compact_summary_colored(&result, 4);

        assert!(output.contains(MINT_ANSI));
        assert!(output.contains(AMBER_ANSI));
        assert!(output.contains(BOLD_ANSI));
        assert!(output.contains(MUTED_ANSI));
        assert!(output.contains(RESET_ANSI));
        assert!(output.contains("████"));
    }
}
