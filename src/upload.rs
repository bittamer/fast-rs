use std::time::Duration;

use anyhow::{Context, Result, bail};
use bytes::Bytes;
use futures_util::stream;
use reqwest::header::{CONTENT_LENGTH, CONTENT_TYPE};
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout_at};

use crate::download::{TransferProgress, calculate_mbps};
use crate::fast_api::SpeedtestTarget;

const UPLOAD_CHUNK_BYTES: usize = 64 * 1024;
#[cfg(not(test))]
const UPLOAD_REQUEST_BYTES: u64 = 4 * 1024 * 1024;
#[cfg(test)]
const UPLOAD_REQUEST_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct UploadResult {
    pub mbps: f64,
    pub bytes_uploaded: u64,
    pub duration_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WorkerResult {
    bytes_uploaded: u64,
}

pub async fn measure_upload(
    client: &reqwest::Client,
    targets: &[SpeedtestTarget],
    connections: usize,
    duration: Duration,
) -> Result<UploadResult> {
    measure_upload_with_progress(
        client,
        targets,
        connections,
        duration,
        TransferProgress::new(),
    )
    .await
}

pub async fn measure_upload_with_progress(
    client: &reqwest::Client,
    targets: &[SpeedtestTarget],
    connections: usize,
    duration: Duration,
    progress: TransferProgress,
) -> Result<UploadResult> {
    if targets.is_empty() {
        bail!("upload test requires at least one target");
    }

    if connections == 0 {
        bail!("upload connection count must be greater than zero");
    }

    if duration.is_zero() {
        bail!("upload duration must be greater than zero");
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

    let mut bytes_uploaded = 0_u64;

    while let Some(join_result) = workers.join_next().await {
        if let Ok(worker_result) = join_result.context("upload worker task failed")? {
            bytes_uploaded = bytes_uploaded.saturating_add(worker_result.bytes_uploaded);
        }
    }

    let duration_seconds = started.elapsed().as_secs_f64();
    if bytes_uploaded == 0 {
        bail!("upload test failed: no bytes uploaded");
    }

    Ok(UploadResult {
        mbps: calculate_mbps(bytes_uploaded, duration_seconds),
        bytes_uploaded,
        duration_seconds,
    })
}

async fn run_worker(
    client: reqwest::Client,
    target: SpeedtestTarget,
    deadline: Instant,
    progress: TransferProgress,
) -> Result<WorkerResult> {
    let mut bytes_uploaded = 0_u64;

    while Instant::now() < deadline {
        let request_progress = TransferProgress::new();
        let body = reqwest::Body::wrap_stream(upload_stream(
            UPLOAD_REQUEST_BYTES,
            deadline,
            request_progress.clone(),
            progress.clone(),
        ));

        let request = client
            .post(target.url.clone())
            .header(CONTENT_TYPE, "application/octet-stream")
            .header(CONTENT_LENGTH, UPLOAD_REQUEST_BYTES)
            .body(body)
            .send();

        match timeout_at(deadline, request).await {
            Ok(Ok(response)) => {
                bytes_uploaded =
                    bytes_uploaded.saturating_add(request_progress.bytes_transferred());
                response
                    .error_for_status()
                    .context("upload request returned an error status")?;
            }
            Ok(Err(error)) => {
                bytes_uploaded =
                    bytes_uploaded.saturating_add(request_progress.bytes_transferred());
                if bytes_uploaded > 0 {
                    break;
                }

                return Err(error).context("upload request failed");
            }
            Err(_) => {
                bytes_uploaded =
                    bytes_uploaded.saturating_add(request_progress.bytes_transferred());
                break;
            }
        }
    }

    Ok(WorkerResult { bytes_uploaded })
}

fn upload_stream(
    total_bytes: u64,
    deadline: Instant,
    request_progress: TransferProgress,
    total_progress: TransferProgress,
) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> + Send + 'static {
    let chunk = Bytes::from(vec![0_u8; UPLOAD_CHUNK_BYTES]);

    stream::unfold((0_u64, chunk), move |(sent, chunk)| {
        let request_progress = request_progress.clone();
        let total_progress = total_progress.clone();

        async move {
            if sent >= total_bytes || Instant::now() >= deadline {
                return None;
            }

            let remaining = total_bytes - sent;
            let chunk_len = remaining.min(chunk.len() as u64) as usize;
            let next_chunk = if chunk_len == chunk.len() {
                chunk.clone()
            } else {
                chunk.slice(..chunk_len)
            };

            request_progress.add_bytes(chunk_len as u64);
            total_progress.add_bytes(chunk_len as u64);

            Some((Ok(next_chunk), (sent + chunk_len as u64, chunk)))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use url::Url;

    #[tokio::test]
    async fn rejects_invalid_inputs() {
        let client = reqwest::Client::new();
        let target = target_for_url("http://127.0.0.1:1/speedtest");

        assert!(
            measure_upload(&client, &[], 1, Duration::from_millis(10))
                .await
                .is_err()
        );
        assert!(
            measure_upload(
                &client,
                std::slice::from_ref(&target),
                0,
                Duration::from_millis(10)
            )
            .await
            .is_err()
        );
        assert!(
            measure_upload(&client, &[target], 1, Duration::ZERO)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn uploads_with_more_connections_than_targets() {
        let server = TestServer::start().await;
        let target = target_for_url(&server.url("/speedtest"));
        let client = reqwest::Client::new();

        let result = measure_upload(&client, &[target], 3, Duration::from_millis(75))
            .await
            .expect("upload should send bytes");

        assert!(result.bytes_uploaded > 0);
        assert!(result.duration_seconds > 0.0);
        assert!(result.mbps > 0.0);
    }

    #[tokio::test]
    async fn upload_progress_updates_and_matches_result_total() {
        let server = TestServer::start().await;
        let target = target_for_url(&server.url("/speedtest"));
        let progress = TransferProgress::new();
        let observer = progress.clone();

        let handle = tokio::spawn(async move {
            let client = reqwest::Client::new();
            let targets = vec![target];

            measure_upload_with_progress(&client, &targets, 2, Duration::from_millis(150), progress)
                .await
        });

        let observed = wait_for_progress(&observer).await;
        let result = handle
            .await
            .expect("upload task should join")
            .expect("upload should send bytes");

        assert!(observed > 0);
        assert_eq!(observer.bytes_transferred(), result.bytes_uploaded);
        assert!(result.mbps > 0.0);
    }

    #[tokio::test]
    async fn tolerates_a_worker_failure_when_other_workers_upload_data() {
        let server = TestServer::start().await;
        let error_server = ErrorServer::start().await;
        let good_target = target_for_url(&server.url("/speedtest"));
        let bad_target = target_for_url(&error_server.url("/speedtest"));
        let client = reqwest::Client::new();

        let result = measure_upload(
            &client,
            &[good_target, bad_target],
            2,
            Duration::from_millis(250),
        )
        .await
        .expect("upload should succeed when one worker sends bytes");

        assert!(result.bytes_uploaded > 0);
    }

    #[tokio::test]
    async fn fails_when_no_bytes_are_uploaded() {
        let target = target_for_url(&unused_local_url().await);
        let client = reqwest::Client::new();

        let error = measure_upload(&client, &[target], 2, Duration::from_millis(25))
            .await
            .expect_err("upload should fail without bytes");

        assert!(error.to_string().contains("no bytes uploaded"));
    }

    #[tokio::test]
    #[ignore = "uses live Fast.com private speedtest URLs"]
    async fn live_upload_probe_accepts_post() {
        let api_url =
            Url::parse(crate::fast_api::DEFAULT_API_URL).expect("default API URL should parse");
        let client = reqwest::Client::new();
        let targets = crate::fast_api::discover_targets(&client, &api_url)
            .await
            .expect("live discovery should return targets");

        let result = measure_upload(&client, &targets[..1], 1, Duration::from_secs(1))
            .await
            .expect("live upload should send bytes");

        assert!(result.bytes_uploaded > 0);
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
        async fn start() -> Self {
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
                        let mut request = Vec::new();
                        let mut buffer = [0_u8; 16 * 1024];

                        let header_end = loop {
                            let Ok(read) = stream.read(&mut buffer).await else {
                                return;
                            };
                            if read == 0 {
                                return;
                            }

                            request.extend_from_slice(&buffer[..read]);
                            if let Some(header_end) = find_header_end(&request) {
                                break header_end;
                            }
                        };

                        let content_length = parse_content_length(&request[..header_end]);
                        let body_start = header_end + 4;
                        while request.len().saturating_sub(body_start) < content_length {
                            let Ok(read) = stream.read(&mut buffer).await else {
                                return;
                            };
                            if read == 0 {
                                return;
                            }

                            request.extend_from_slice(&buffer[..read]);
                        }

                        let _ = stream
                            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                            .await;
                    });
                }
            });

            Self { address }
        }

        fn url(&self, path: &str) -> String {
            format!("http://{}{}", self.address, path)
        }
    }

    struct ErrorServer {
        address: std::net::SocketAddr,
    }

    impl ErrorServer {
        async fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0")
                .await
                .expect("error server should bind");
            let address = listener
                .local_addr()
                .expect("error server should have addr");

            tokio::spawn(async move {
                loop {
                    let Ok((mut stream, _)) = listener.accept().await else {
                        break;
                    };

                    tokio::spawn(async move {
                        let _ = stream
                            .write_all(
                                b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            )
                            .await;
                    });
                }
            });

            Self { address }
        }

        fn url(&self, path: &str) -> String {
            format!("http://{}{}", self.address, path)
        }
    }

    fn find_header_end(request: &[u8]) -> Option<usize> {
        request.windows(4).position(|window| window == b"\r\n\r\n")
    }

    fn parse_content_length(headers: &[u8]) -> usize {
        let headers = String::from_utf8_lossy(headers);
        headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse().ok())
                    .flatten()
            })
            .unwrap_or(0)
    }
}
