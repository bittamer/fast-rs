use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout_at};

use crate::fast_api::SpeedtestTarget;

#[derive(Debug, Clone, PartialEq)]
pub struct DownloadResult {
    pub mbps: f64,
    pub bytes_downloaded: u64,
    pub duration_seconds: f64,
}

#[derive(Debug, Clone, Default)]
pub struct TransferProgress {
    bytes_transferred: Arc<AtomicU64>,
}

impl TransferProgress {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bytes_transferred(&self) -> u64 {
        self.bytes_transferred.load(Ordering::Relaxed)
    }

    pub(crate) fn add_bytes(&self, bytes: u64) {
        let mut current = self.bytes_transferred.load(Ordering::Relaxed);

        loop {
            let next = current.saturating_add(bytes);
            match self.bytes_transferred.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual) => current = actual,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WorkerResult {
    bytes_downloaded: u64,
}

pub async fn measure_download(
    client: &reqwest::Client,
    targets: &[SpeedtestTarget],
    connections: usize,
    duration: Duration,
) -> Result<DownloadResult> {
    measure_download_with_progress(
        client,
        targets,
        connections,
        duration,
        TransferProgress::new(),
    )
    .await
}

pub async fn measure_download_with_progress(
    client: &reqwest::Client,
    targets: &[SpeedtestTarget],
    connections: usize,
    duration: Duration,
    progress: TransferProgress,
) -> Result<DownloadResult> {
    if targets.is_empty() {
        bail!("download test requires at least one target");
    }

    if connections == 0 {
        bail!("download connection count must be greater than zero");
    }

    if duration.is_zero() {
        bail!("download duration must be greater than zero");
    }

    let started = Instant::now();
    let deadline = started + duration;
    let mut workers = JoinSet::new();

    for connection_index in 0..connections {
        let client = client.clone();
        let target = targets[connection_index % targets.len()].clone();
        let progress = progress.clone();

        workers.spawn(async move { run_worker(client, target, deadline, progress).await });
    }

    let mut bytes_downloaded = 0_u64;

    while let Some(join_result) = workers.join_next().await {
        if let Ok(worker_result) = join_result.context("download worker task failed")? {
            bytes_downloaded = bytes_downloaded.saturating_add(worker_result.bytes_downloaded);
        }
    }

    let duration_seconds = started.elapsed().as_secs_f64();
    if bytes_downloaded == 0 {
        bail!("download test failed: no bytes received");
    }

    Ok(DownloadResult {
        mbps: calculate_mbps(bytes_downloaded, duration_seconds),
        bytes_downloaded,
        duration_seconds,
    })
}

async fn run_worker(
    client: reqwest::Client,
    target: SpeedtestTarget,
    deadline: Instant,
    progress: TransferProgress,
) -> Result<WorkerResult> {
    let mut bytes_downloaded = 0_u64;

    while Instant::now() < deadline {
        let response = match timeout_at(deadline, client.get(target.url.clone()).send()).await {
            Ok(Ok(response)) => response,
            Ok(Err(error)) => return Err(error).context("download request failed"),
            Err(_) => break,
        };

        let response = response
            .error_for_status()
            .context("download request returned an error status")?;
        let mut stream = response.bytes_stream();

        loop {
            match timeout_at(deadline, stream.next()).await {
                Ok(Some(Ok(chunk))) => {
                    let chunk_len = chunk.len() as u64;
                    bytes_downloaded = bytes_downloaded.saturating_add(chunk_len);
                    progress.add_bytes(chunk_len);
                }
                Ok(Some(Err(error))) => {
                    return Err(error).context("download response body read failed");
                }
                Ok(None) | Err(_) => break,
            }

            if Instant::now() >= deadline {
                break;
            }
        }
    }

    Ok(WorkerResult { bytes_downloaded })
}

pub fn calculate_mbps(bytes_downloaded: u64, duration_seconds: f64) -> f64 {
    if duration_seconds <= 0.0 {
        return 0.0;
    }

    bytes_downloaded as f64 * 8.0 / duration_seconds / 1_000_000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use url::Url;

    #[test]
    fn calculates_mbps() {
        assert_eq!(calculate_mbps(125_000_000, 1.0), 1_000.0);
        assert_eq!(calculate_mbps(0, 10.0), 0.0);
        assert_eq!(calculate_mbps(1_000, 0.0), 0.0);
    }

    #[test]
    fn transfer_progress_counts_and_saturates() {
        let progress = TransferProgress::new();

        progress.add_bytes(42);
        assert_eq!(progress.bytes_transferred(), 42);

        progress.add_bytes(u64::MAX);
        assert_eq!(progress.bytes_transferred(), u64::MAX);
    }

    #[tokio::test]
    async fn rejects_invalid_inputs() {
        let client = reqwest::Client::new();
        let target = target_for_url("http://127.0.0.1:1/speedtest");

        assert!(
            measure_download(&client, &[], 1, Duration::from_millis(10))
                .await
                .is_err()
        );
        assert!(
            measure_download(
                &client,
                std::slice::from_ref(&target),
                0,
                Duration::from_millis(10)
            )
            .await
            .is_err()
        );
        assert!(
            measure_download(&client, &[target], 1, Duration::ZERO)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn downloads_with_more_connections_than_targets() {
        let server = TestServer::start(&[0_u8; 8_192]).await;
        let target = target_for_url(&server.url("/speedtest"));
        let client = reqwest::Client::new();

        let result = measure_download(&client, &[target], 3, Duration::from_millis(75))
            .await
            .expect("download should receive bytes");

        assert!(result.bytes_downloaded > 0);
        assert!(result.duration_seconds > 0.0);
        assert!(result.mbps > 0.0);
    }

    #[tokio::test]
    async fn download_progress_updates_and_matches_result_total() {
        let server = TestServer::start(&[0_u8; 16_384]).await;
        let target = target_for_url(&server.url("/speedtest"));
        let progress = TransferProgress::new();
        let observer = progress.clone();

        let handle = tokio::spawn(async move {
            let client = reqwest::Client::new();
            let targets = vec![target];

            measure_download_with_progress(
                &client,
                &targets,
                2,
                Duration::from_millis(100),
                progress,
            )
            .await
        });

        let observed = wait_for_progress(&observer).await;
        let result = handle
            .await
            .expect("download task should join")
            .expect("download should receive bytes");

        assert!(observed > 0);
        assert_eq!(observer.bytes_transferred(), result.bytes_downloaded);
        assert!(result.mbps > 0.0);
    }

    #[tokio::test]
    async fn tolerates_a_worker_failure_when_other_workers_receive_data() {
        let server = TestServer::start(&[1_u8; 4_096]).await;
        let good_target = target_for_url(&server.url("/speedtest"));
        let bad_target = target_for_url(&unused_local_url().await);
        let client = reqwest::Client::new();

        let result = measure_download(
            &client,
            &[good_target, bad_target],
            2,
            Duration::from_millis(75),
        )
        .await
        .expect("download should succeed when one worker receives bytes");

        assert!(result.bytes_downloaded > 0);
    }

    #[tokio::test]
    async fn fails_when_no_bytes_are_received() {
        let target = target_for_url(&unused_local_url().await);
        let client = reqwest::Client::new();

        let error = measure_download(&client, &[target], 2, Duration::from_millis(25))
            .await
            .expect_err("download should fail without bytes");

        assert!(error.to_string().contains("no bytes received"));
    }

    fn target_for_url(url: &str) -> SpeedtestTarget {
        let url = Url::parse(url).expect("url should parse");
        let host = url.host_str().map(str::to_owned);
        SpeedtestTarget { url, host }
    }

    async fn unused_local_url() -> String {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test port should bind");
        let address = listener
            .local_addr()
            .expect("test listener should have addr");
        drop(listener);
        format!("http://{address}/speedtest")
    }

    async fn wait_for_progress(progress: &TransferProgress) -> u64 {
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                let bytes = progress.bytes_transferred();
                if bytes > 0 {
                    return bytes;
                }

                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("progress should update")
    }

    struct TestServer {
        address: std::net::SocketAddr,
    }

    impl TestServer {
        async fn start(body: &'static [u8]) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0")
                .await
                .expect("test server should bind");
            let address = listener.local_addr().expect("test server should have addr");

            tokio::spawn(async move {
                loop {
                    let Ok((mut stream, _)) = listener.accept().await else {
                        break;
                    };

                    tokio::spawn(async move {
                        let mut request = [0_u8; 1024];
                        let _ = stream.read(&mut request).await;
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(header.as_bytes()).await;
                        let _ = stream.write_all(body).await;
                    });
                }
            });

            Self { address }
        }

        fn url(&self, path: &str) -> String {
            format!("http://{}{}", self.address, path)
        }
    }
}
