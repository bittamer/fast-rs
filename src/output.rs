use anyhow::Result;

use crate::result::TestResult;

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
        OutputFormat::Simple => Ok(render_simple(result)),
    }
}

pub fn render_text(result: &TestResult) -> String {
    let server = result.server_host.as_deref().unwrap_or("unknown");

    format!(
        "Download: {:.1} Mbps\nLatency:  {:.1} ms\nJitter:   {:.1} ms\nServer:   {server}\n",
        result.download_mbps, result.latency_ms, result.jitter_ms
    )
}

pub fn render_json(result: &TestResult) -> Result<String> {
    let mut output = serde_json::to_string_pretty(result)?;
    output.push('\n');
    Ok(output)
}

pub fn render_simple(result: &TestResult) -> String {
    format!("{:.1}\n", result.download_mbps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_result() -> TestResult {
        TestResult {
            download_mbps: 418.7,
            latency_ms: 23.4,
            jitter_ms: 3.8,
            bytes_downloaded: 523_375_000,
            duration_seconds: 10.0,
            connections: 8,
            latency_samples: vec![22.8, 23.9, 23.1],
            server_count: 3,
            server_host: Some("nrt20s12.netflix.com".to_owned()),
        }
    }

    #[test]
    fn renders_human_readable_text() {
        assert_eq!(
            render_text(&sample_result()),
            "Download: 418.7 Mbps\nLatency:  23.4 ms\nJitter:   3.8 ms\nServer:   nrt20s12.netflix.com\n"
        );
    }

    #[test]
    fn renders_unknown_server_when_host_is_missing() {
        let mut result = sample_result();
        result.server_host = None;

        assert!(render_text(&result).contains("Server:   unknown\n"));
    }

    #[test]
    fn renders_simple_output_as_only_one_numeric_value() {
        assert_eq!(render_simple(&sample_result()), "418.7\n");
    }

    #[test]
    fn renders_json_output_as_valid_json_only() {
        let output = render_json(&sample_result()).expect("JSON should render");
        let parsed: serde_json::Value =
            serde_json::from_str(&output).expect("output should be valid JSON");

        assert_eq!(parsed["download_mbps"], 418.7);
        assert_eq!(parsed["latency_ms"], 23.4);
        assert_eq!(parsed["jitter_ms"], 3.8);
        assert_eq!(parsed["server_host"], "nrt20s12.netflix.com");
    }

    #[test]
    fn dispatches_by_output_format() {
        let result = sample_result();

        assert_eq!(render(&result, OutputFormat::Simple).unwrap(), "418.7\n");
        assert!(
            render(&result, OutputFormat::Text)
                .unwrap()
                .starts_with("Download: 418.7 Mbps\n")
        );
        assert!(
            render(&result, OutputFormat::Json)
                .unwrap()
                .starts_with("{\n")
        );
    }
}
