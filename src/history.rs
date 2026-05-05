use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use directories::ProjectDirs;

use crate::result::TestResult;

const QUALIFIER: &str = "dev";
const ORGANIZATION: &str = "fast-rs";
const APPLICATION: &str = "fast-rs";
const HISTORY_FILE_NAME: &str = "history.jsonl";

pub fn default_history_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from(QUALIFIER, ORGANIZATION, APPLICATION)
        .context("could not determine platform data directory for history")?;

    Ok(dirs.data_dir().join(HISTORY_FILE_NAME))
}

pub fn append_result(path: &Path, result: &TestResult) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create history directory {}", parent.display()))?;
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("failed to open history file {}", path.display()))?;

    serde_json::to_writer(&mut file, result).context("failed to serialize history result")?;
    file.write_all(b"\n")
        .context("failed to write history newline")?;

    Ok(())
}

pub fn read_results(path: &Path) -> Result<Vec<TestResult>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("failed to open history file {}", path.display()));
        }
    };

    let reader = BufReader::new(file);
    let mut results = Vec::new();

    for (line_index, line) in reader.lines().enumerate() {
        let line_number = line_index + 1;
        let line = line.with_context(|| {
            format!(
                "failed to read line {line_number} from history file {}",
                path.display()
            )
        })?;

        if line.trim().is_empty() {
            continue;
        }

        let result = serde_json::from_str::<TestResult>(&line).with_context(|| {
            format!(
                "failed to parse history record at line {line_number} in {}",
                path.display()
            )
        })?;

        results.push(result);
    }

    Ok(results)
}

pub fn latest_result(path: &Path) -> Result<Option<TestResult>> {
    Ok(read_results(path)?.pop())
}

pub fn clear_history(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create history directory {}", parent.display()))?;
    }

    File::create(path)
        .with_context(|| format!("failed to clear history file {}", path.display()))?;

    Ok(())
}

pub fn require_clear_confirmation(yes: bool) -> Result<()> {
    if !yes {
        bail!("history clear requires --yes");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use tempfile::tempdir;

    use crate::result::{LatencySummary, RESULT_SCHEMA_VERSION, ThroughputResult};

    fn sample_result(mbps: f64) -> TestResult {
        TestResult {
            schema_version: RESULT_SCHEMA_VERSION,
            timestamp: chrono::Utc
                .with_ymd_and_hms(2026, 5, 5, 10, 15, 30)
                .unwrap(),
            download: Some(ThroughputResult {
                mbps,
                bytes: 1_000,
                duration_seconds: 1.0,
                connections: 1,
            }),
            upload: None,
            unloaded_latency: Some(LatencySummary {
                latency_ms: 10.0,
                jitter_ms: 1.0,
                samples: vec![9.0, 11.0],
                attempted_samples: 2,
                failed_samples: 0,
            }),
            loaded_download_latency: None,
            loaded_upload_latency: None,
            server_count: 1,
            server_host: Some("example.test".to_owned()),
        }
    }

    #[test]
    fn default_history_path_resolves_to_jsonl() {
        let path = default_history_path().expect("default history path should resolve");

        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("history.jsonl")
        );
    }

    #[test]
    fn append_creates_parent_directories_and_read_returns_file_order() {
        let dir = tempdir().expect("temp dir should create");
        let path = dir.path().join("nested").join("history.jsonl");

        append_result(&path, &sample_result(10.0)).expect("first append should succeed");
        append_result(&path, &sample_result(20.0)).expect("second append should succeed");

        let results = read_results(&path).expect("history should read");

        assert_eq!(results.len(), 2);
        assert_eq!(results[0].download.as_ref().unwrap().mbps, 10.0);
        assert_eq!(results[1].download.as_ref().unwrap().mbps, 20.0);
    }

    #[test]
    fn read_missing_history_returns_empty_results() {
        let dir = tempdir().expect("temp dir should create");
        let path = dir.path().join("missing.jsonl");

        assert!(
            read_results(&path)
                .expect("missing history should read")
                .is_empty()
        );
    }

    #[test]
    fn latest_returns_last_record() {
        let dir = tempdir().expect("temp dir should create");
        let path = dir.path().join("history.jsonl");

        append_result(&path, &sample_result(10.0)).expect("first append should succeed");
        append_result(&path, &sample_result(20.0)).expect("second append should succeed");

        let latest = latest_result(&path)
            .expect("latest should read")
            .expect("latest should exist");

        assert_eq!(latest.download.as_ref().unwrap().mbps, 20.0);
    }

    #[test]
    fn clear_truncates_history() {
        let dir = tempdir().expect("temp dir should create");
        let path = dir.path().join("history.jsonl");

        append_result(&path, &sample_result(10.0)).expect("append should succeed");
        clear_history(&path).expect("clear should succeed");

        assert!(read_results(&path).expect("history should read").is_empty());
    }

    #[test]
    fn read_ignores_blank_lines() {
        let dir = tempdir().expect("temp dir should create");
        let path = dir.path().join("history.jsonl");
        let mut file = File::create(&path).expect("file should create");
        writeln!(file).expect("blank line should write");
        serde_json::to_writer(&mut file, &sample_result(10.0)).expect("result should write");
        writeln!(file).expect("newline should write");

        let results = read_results(&path).expect("history should read");

        assert_eq!(results.len(), 1);
    }

    #[test]
    fn malformed_line_reports_line_number() {
        let dir = tempdir().expect("temp dir should create");
        let path = dir.path().join("history.jsonl");
        fs::write(&path, "\nnot json\n").expect("file should write");

        let error = read_results(&path).expect_err("malformed history should fail");

        assert!(error.to_string().contains("line 2"));
    }

    #[test]
    fn clear_requires_confirmation() {
        assert!(require_clear_confirmation(false).is_err());
        assert!(require_clear_confirmation(true).is_ok());
    }
}
