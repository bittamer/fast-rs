use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const RESULT_SCHEMA_VERSION: u16 = 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
    pub schema_version: u16,
    pub timestamp: DateTime<Utc>,
    pub download: Option<ThroughputResult>,
    pub upload: Option<ThroughputResult>,
    pub unloaded_latency: Option<LatencySummary>,
    pub loaded_download_latency: Option<LatencySummary>,
    pub loaded_upload_latency: Option<LatencySummary>,
    pub server_count: usize,
    pub server_host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThroughputResult {
    pub mbps: f64,
    pub bytes: u64,
    pub duration_seconds: f64,
    pub connections: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatencySummary {
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub samples: Vec<f64>,
    pub attempted_samples: usize,
    pub failed_samples: usize,
}
