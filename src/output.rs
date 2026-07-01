use anyhow::{Result, bail};

use crate::result::TestResult;

#[path = "ui.rs"]
pub mod ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
    Simple,
}

pub fn render(result: &TestResult, format: OutputFormat) -> Result<String> {
    match format {
        OutputFormat::Text => Ok(render_text(result)),
        OutputFormat::Json => render_json(result),
        OutputFormat::Simple => render_simple(result),
    }
}

pub fn render_text(result: &TestResult) -> String {
    ui::compact_summary(result, 20)
}

pub fn render_text_colored(result: &TestResult) -> String {
    ui::compact_summary_colored(result, 20)
}

pub fn render_json(result: &TestResult) -> Result<String> {
    let mut output = serde_json::to_string_pretty(result)?;
    output.push('\n');
    Ok(output)
}

pub fn render_simple(result: &TestResult) -> Result<String> {
    let Some(download) = &result.download else {
        bail!("simple output requires a download result");
    };

    Ok(format!("{:.1}\n", download.mbps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    use crate::result::{LatencySummary, RESULT_SCHEMA_VERSION, ThroughputResult};

    fn sample_result() -> TestResult {
        TestResult {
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
        }
    }

    #[test]
    fn renders_human_readable_text() {
        let output = render_text(&sample_result());

        assert!(output.starts_with("down      418.7 Mbps  "));
        assert!(output.contains("latency    23.4 ms"));
        assert!(output.contains("jitter  3.8 ms"));
        assert!(output.contains("server   nrt20s12.netflix.com"));
        assert!(!output.contains("\x1b["));
    }

    #[test]
    fn renders_colored_human_readable_text() {
        let output = render_text_colored(&sample_result());

        assert!(output.contains(ui::MINT_ANSI));
        assert!(output.contains(ui::AMBER_ANSI));
        assert!(output.contains(ui::RESET_ANSI));
    }

    #[test]
    fn renders_unknown_server_when_host_is_missing() {
        let mut result = sample_result();
        result.server_host = None;

        assert!(render_text(&result).contains("server   unknown"));
    }

    #[test]
    fn renders_simple_output_as_only_one_numeric_value() {
        assert_eq!(render_simple(&sample_result()).unwrap(), "418.7\n");
    }

    #[test]
    fn rejects_simple_output_without_download_result() {
        let mut result = sample_result();
        result.download = None;

        assert!(render_simple(&result).is_err());
    }

    #[test]
    fn renders_json_output_as_valid_json_only() {
        let output = render_json(&sample_result()).expect("JSON should render");
        let parsed: serde_json::Value =
            serde_json::from_str(&output).expect("output should be valid JSON");

        assert_eq!(parsed["schema_version"], RESULT_SCHEMA_VERSION);
        assert_eq!(parsed["download"]["mbps"], 418.7);
        assert_eq!(parsed["unloaded_latency"]["latency_ms"], 23.4);
        assert_eq!(parsed["unloaded_latency"]["jitter_ms"], 3.8);
        assert_eq!(parsed["server_host"], "nrt20s12.netflix.com");
    }

    #[test]
    fn renders_text_with_all_sections() {
        let mut result = sample_result();
        result.upload = Some(ThroughputResult {
            mbps: 42.1,
            bytes: 52_625_000,
            duration_seconds: 10.0,
            connections: 8,
        });
        result.loaded_download_latency = Some(LatencySummary {
            latency_ms: 96.2,
            jitter_ms: 11.5,
            samples: vec![90.0, 100.0, 98.6],
            attempted_samples: 3,
            failed_samples: 0,
        });
        result.loaded_upload_latency = Some(LatencySummary {
            latency_ms: 84.7,
            jitter_ms: 9.9,
            samples: vec![80.0, 89.0, 85.1],
            attempted_samples: 3,
            failed_samples: 0,
        });

        let output = render_text(&result);

        assert!(output.contains("down      418.7 Mbps  "));
        assert!(output.contains("up         42.1 Mbps  "));
        assert!(output.contains("96.2 ms"));
        assert!(output.contains("84.7 ms"));
        assert!(output.contains("down lat"));
        assert!(output.contains("up lat"));
        assert!(output.contains("jitter  9.9 ms"));
    }

    #[test]
    fn renders_text_with_only_upload() {
        let mut result = sample_result();
        result.download = None;
        result.upload = Some(ThroughputResult {
            mbps: 42.1,
            bytes: 52_625_000,
            duration_seconds: 10.0,
            connections: 8,
        });

        let output = render_text(&result);

        assert!(!output.contains("down"));
        assert!(output.contains("up         42.1 Mbps  "));
    }

    #[test]
    fn dispatches_by_output_format() {
        let result = sample_result();

        assert_eq!(render(&result, OutputFormat::Simple).unwrap(), "418.7\n");
        assert!(
            render(&result, OutputFormat::Text)
                .unwrap()
                .starts_with("down      418.7 Mbps  ")
        );
        assert!(
            render(&result, OutputFormat::Json)
                .unwrap()
                .starts_with("{\n")
        );
    }
}
