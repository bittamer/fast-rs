use crate::result::TestResult;

pub const EMPTY_HISTORY_MESSAGE: &str = "No history";

const TIME_WIDTH: usize = 16;
const THROUGHPUT_WIDTH: usize = 10;
const LATENCY_WIDTH: usize = 7;

pub fn render_list(results: &[TestResult]) -> String {
    if results.is_empty() {
        return format!("{EMPTY_HISTORY_MESSAGE}\n");
    }

    let mut output = String::new();
    output.push_str(&format!(
        "{:<TIME_WIDTH$}  {:>THROUGHPUT_WIDTH$}  {:>THROUGHPUT_WIDTH$}  {:>LATENCY_WIDTH$}  {}\n",
        "time", "down", "up", "lat", "server"
    ));

    for result in results {
        output.push_str(&render_row(result));
        output.push('\n');
    }

    output
}

pub fn render_row(result: &TestResult) -> String {
    let timestamp = result.timestamp.format("%Y-%m-%d %H:%M").to_string();
    let download = result
        .download
        .as_ref()
        .map(|value| format!("{:.1} mbps", value.mbps))
        .unwrap_or_else(|| "-".to_owned());
    let upload = result
        .upload
        .as_ref()
        .map(|value| format!("{:.1} mbps", value.mbps))
        .unwrap_or_else(|| "-".to_owned());
    let latency = result
        .unloaded_latency
        .as_ref()
        .map(|value| format!("{:.1} ms", value.latency_ms))
        .unwrap_or_else(|| "-".to_owned());
    let server = result.server_host.as_deref().unwrap_or("-");

    format!(
        "{timestamp:<TIME_WIDTH$}  {download:>THROUGHPUT_WIDTH$}  {upload:>THROUGHPUT_WIDTH$}  {latency:>LATENCY_WIDTH$}  {server}"
    )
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
            upload: Some(ThroughputResult {
                mbps: 42.1,
                bytes: 52_625_000,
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
        }
    }

    #[test]
    fn formats_row_with_download_and_upload() {
        assert_eq!(
            render_row(&sample_result()),
            "2026-05-05 10:15  418.7 mbps   42.1 mbps  23.4 ms  nrt20s12.netflix.com"
        );
    }

    #[test]
    fn formats_row_with_upload_only() {
        let mut result = sample_result();
        result.download = None;

        assert_eq!(
            render_row(&result),
            "2026-05-05 10:15           -   42.1 mbps  23.4 ms  nrt20s12.netflix.com"
        );
    }

    #[test]
    fn formats_row_with_missing_server() {
        let mut result = sample_result();
        result.server_host = None;

        assert_eq!(
            render_row(&result),
            "2026-05-05 10:15  418.7 mbps   42.1 mbps  23.4 ms  -"
        );
    }

    #[test]
    fn renders_list_with_header_and_newline() {
        assert_eq!(
            render_list(&[sample_result()]),
            "time                    down          up      lat  server\n2026-05-05 10:15  418.7 mbps   42.1 mbps  23.4 ms  nrt20s12.netflix.com\n"
        );
    }
}
