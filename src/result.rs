use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
    pub download_mbps: f64,
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub bytes_downloaded: u64,
    pub duration_seconds: f64,
    pub connections: usize,
    pub latency_samples: Vec<f64>,
    pub server_count: usize,
    pub server_host: Option<String>,
}
