use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use reqwest::header::{CONTENT_LENGTH, RANGE};

use crate::fast_api::{SpeedtestTarget, latency_probe_url};

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyResult {
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub samples: Vec<f64>,
    pub attempted_samples: usize,
    pub failed_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyProbe {
    HeadThenRangedGet,
    ZeroBytePost,
}

pub async fn measure_latency(
    client: &reqwest::Client,
    target: &SpeedtestTarget,
    sample_count: usize,
    request_timeout: Duration,
) -> Result<LatencyResult> {
    if sample_count == 0 {
        bail!("latency sample count must be greater than zero");
    }

    let mut samples = Vec::with_capacity(sample_count);
    let mut failed_samples = 0;

    for _ in 0..sample_count {
        match sample_latency(
            client,
            target,
            request_timeout,
            LatencyProbe::HeadThenRangedGet,
        )
        .await
        {
            Ok(duration) => samples.push(duration.as_secs_f64() * 1_000.0),
            Err(_) => failed_samples += 1,
        }
    }

    if samples.is_empty() {
        bail!("latency test failed: all {sample_count} samples failed");
    }

    let latency_ms = median(&samples).expect("samples is non-empty");
    let jitter_ms = jitter(&samples);

    Ok(LatencyResult {
        latency_ms,
        jitter_ms,
        samples,
        attempted_samples: sample_count,
        failed_samples,
    })
}

pub async fn measure_latency_for_duration(
    client: &reqwest::Client,
    target: &SpeedtestTarget,
    interval: Duration,
    duration: Duration,
    request_timeout: Duration,
    probe: LatencyProbe,
) -> Result<LatencyResult> {
    if interval.is_zero() {
        bail!("loaded latency interval must be greater than zero");
    }

    if duration.is_zero() {
        bail!("loaded latency duration must be greater than zero");
    }

    let started = Instant::now();
    let deadline = started + duration;
    let mut samples = Vec::new();
    let mut attempted_samples = 0;
    let mut failed_samples = 0;

    loop {
        attempted_samples += 1;
        match sample_latency(client, target, request_timeout, probe).await {
            Ok(duration) => samples.push(duration.as_secs_f64() * 1_000.0),
            Err(_) => failed_samples += 1,
        }

        let now = Instant::now();
        if now >= deadline {
            break;
        }

        tokio::time::sleep((deadline - now).min(interval)).await;
    }

    if samples.is_empty() {
        bail!("loaded latency test failed: all {attempted_samples} samples failed");
    }

    let latency_ms = median(&samples).expect("samples is non-empty");
    let jitter_ms = jitter(&samples);

    Ok(LatencyResult {
        latency_ms,
        jitter_ms,
        samples,
        attempted_samples,
        failed_samples,
    })
}

async fn sample_latency(
    client: &reqwest::Client,
    target: &SpeedtestTarget,
    request_timeout: Duration,
    probe: LatencyProbe,
) -> Result<Duration> {
    match probe {
        LatencyProbe::HeadThenRangedGet => {
            match time_head_request(client, target, request_timeout).await {
                Ok(duration) => Ok(duration),
                Err(_) => time_ranged_get_request(client, target, request_timeout).await,
            }
        }
        LatencyProbe::ZeroBytePost => {
            match time_zero_byte_post_request(client, target, request_timeout).await {
                Ok(duration) => Ok(duration),
                Err(_) => time_ranged_get_request(client, target, request_timeout).await,
            }
        }
    }
}

async fn time_head_request(
    client: &reqwest::Client,
    target: &SpeedtestTarget,
    request_timeout: Duration,
) -> Result<Duration> {
    let started = Instant::now();
    let response = tokio::time::timeout(request_timeout, client.head(target.url.clone()).send())
        .await
        .context("latency HEAD request timed out")?
        .context("latency HEAD request failed")?;

    if !response.status().is_success() {
        bail!("latency HEAD request returned {}", response.status());
    }

    Ok(started.elapsed())
}

async fn time_ranged_get_request(
    client: &reqwest::Client,
    target: &SpeedtestTarget,
    request_timeout: Duration,
) -> Result<Duration> {
    let started = Instant::now();
    let response = tokio::time::timeout(
        request_timeout,
        client
            .get(target.url.clone())
            .header(RANGE, "bytes=0-0")
            .send(),
    )
    .await
    .context("latency ranged GET request timed out")?
    .context("latency ranged GET request failed")?;

    if !response.status().is_success() {
        bail!("latency ranged GET request returned {}", response.status());
    }

    let mut stream = response.bytes_stream();
    let next_chunk = tokio::time::timeout(request_timeout, stream.next())
        .await
        .context("latency ranged GET body read timed out")?;

    if let Some(chunk) = next_chunk {
        chunk.context("latency ranged GET body read failed")?;
    }

    Ok(started.elapsed())
}

async fn time_zero_byte_post_request(
    client: &reqwest::Client,
    target: &SpeedtestTarget,
    request_timeout: Duration,
) -> Result<Duration> {
    let started = Instant::now();
    let response = tokio::time::timeout(
        request_timeout,
        client
            .post(latency_probe_url(target))
            .header(CONTENT_LENGTH, 0)
            .send(),
    )
    .await
    .context("latency zero-byte POST request timed out")?
    .context("latency zero-byte POST request failed")?;

    if !response.status().is_success() {
        bail!(
            "latency zero-byte POST request returned {}",
            response.status()
        );
    }

    Ok(started.elapsed())
}

pub fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }

    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);

    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        Some((sorted[mid - 1] + sorted[mid]) / 2.0)
    } else {
        Some(sorted[mid])
    }
}

pub fn jitter(samples: &[f64]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }

    let total_delta: f64 = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .sum();

    total_delta / (samples.len() - 1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use url::Url;

    #[test]
    fn median_returns_none_for_empty_input() {
        assert_eq!(median(&[]), None);
    }

    #[test]
    fn median_returns_middle_value_for_odd_input() {
        assert_eq!(median(&[30.0, 10.0, 20.0]), Some(20.0));
    }

    #[test]
    fn median_averages_middle_values_for_even_input() {
        assert_eq!(median(&[30.0, 10.0, 40.0, 20.0]), Some(25.0));
    }

    #[test]
    fn jitter_is_zero_with_fewer_than_two_samples() {
        assert_eq!(jitter(&[]), 0.0);
        assert_eq!(jitter(&[12.5]), 0.0);
    }

    #[test]
    fn jitter_averages_absolute_consecutive_deltas() {
        let samples = [10.0, 15.0, 12.0, 20.0];

        assert_eq!(jitter(&samples), (5.0 + 3.0 + 8.0) / 3.0);
    }

    #[tokio::test]
    async fn measure_latency_falls_back_to_ranged_get_when_head_fails() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test server should bind");
        let address = listener.local_addr().expect("test server should have addr");

        tokio::spawn(async move {
            serve_response(&listener, b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            serve_response(
                &listener,
                b"HTTP/1.1 206 Partial Content\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx",
            )
            .await;
        });

        let target = SpeedtestTarget {
            url: Url::parse(&format!("http://{address}/speedtest")).expect("url should parse"),
            host: Some(address.ip().to_string()),
        };
        let client = reqwest::Client::new();

        let result = measure_latency(&client, &target, 1, Duration::from_secs(2))
            .await
            .expect("ranged GET fallback should succeed");

        assert_eq!(result.attempted_samples, 1);
        assert_eq!(result.failed_samples, 0);
        assert_eq!(result.samples.len(), 1);
    }

    #[tokio::test]
    async fn measure_latency_fails_when_all_samples_fail() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test server should bind");
        let address = listener.local_addr().expect("test server should have addr");

        tokio::spawn(async move {
            serve_response(
                &listener,
                b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await;
            serve_response(
                &listener,
                b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await;
        });

        let target = SpeedtestTarget {
            url: Url::parse(&format!("http://{address}/speedtest")).expect("url should parse"),
            host: Some(address.ip().to_string()),
        };
        let client = reqwest::Client::new();

        let error = measure_latency(&client, &target, 1, Duration::from_secs(2))
            .await
            .expect_err("all failed samples should fail latency");

        assert!(error.to_string().contains("all 1 samples failed"));
    }

    #[tokio::test]
    async fn measure_latency_for_duration_takes_multiple_samples() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test server should bind");
        let address = listener.local_addr().expect("test server should have addr");

        tokio::spawn(async move {
            for _ in 0..3 {
                serve_response(
                    &listener,
                    b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await;
            }
        });

        let target = SpeedtestTarget {
            url: Url::parse(&format!("http://{address}/speedtest")).expect("url should parse"),
            host: Some(address.ip().to_string()),
        };
        let client = reqwest::Client::new();

        let result = measure_latency_for_duration(
            &client,
            &target,
            Duration::from_millis(10),
            Duration::from_millis(25),
            Duration::from_secs(2),
            LatencyProbe::ZeroBytePost,
        )
        .await
        .expect("duration sampler should succeed");

        assert!(result.attempted_samples >= 2);
        assert_eq!(result.failed_samples, 0);
        assert_eq!(result.samples.len(), result.attempted_samples);
    }

    #[tokio::test]
    async fn measure_latency_for_duration_fails_when_all_samples_fail() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test server should bind");
        let address = listener.local_addr().expect("test server should have addr");

        tokio::spawn(async move {
            for _ in 0..3 {
                serve_response(
                    &listener,
                    b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await;
                serve_response(
                    &listener,
                    b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await;
            }
        });

        let target = SpeedtestTarget {
            url: Url::parse(&format!("http://{address}/speedtest")).expect("url should parse"),
            host: Some(address.ip().to_string()),
        };
        let client = reqwest::Client::new();

        let error = measure_latency_for_duration(
            &client,
            &target,
            Duration::from_millis(10),
            Duration::from_millis(25),
            Duration::from_secs(2),
            LatencyProbe::ZeroBytePost,
        )
        .await
        .expect_err("all failed samples should fail loaded latency");

        assert!(error.to_string().contains("all"));
    }

    async fn serve_response(listener: &TcpListener, response: &[u8]) {
        let (mut stream, _) = listener.accept().await.expect("server should accept");
        let mut request = [0_u8; 1024];
        let _ = stream.read(&mut request).await.expect("server should read");
        stream
            .write_all(response)
            .await
            .expect("server should respond");
    }
}
