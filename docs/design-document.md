# fast-rs Design Document

Status: this is the original MVP design document. The current CLI has since added upload, loaded latency, history, live terminal progress, and compact final text output; see `README.md` for current user-facing behavior.

## Overview

`fast-rs` is a personal-use Rust CLI for measuring internet connection quality using Fast.com/Netflix-style test infrastructure. The MVP reports three metrics:

- Download throughput
- Unloaded HTTP latency
- HTTP jitter

The tool is intended to be portable, scriptable, and easy to maintain when Fast.com internals change. It is not intended to certify bandwidth or replace enterprise-grade network measurement tools.

## Goals

- Provide a single Rust binary with no runtime dependencies.
- Run a useful speed test with default settings: `fast-rs`.
- Report download speed, latency, and jitter.
- Support human-readable and JSON output.
- Keep Fast.com-specific API behavior isolated in one module.
- Fail clearly when the Fast.com endpoint changes or the network is unavailable.

## Non-Goals

- Exact reproduction of Fast.com web UI heuristics.
- Enterprise bandwidth certification.
- ICMP ping support in the MVP.
- Upload speed in the MVP.
- Loaded latency or bufferbloat measurement in the MVP.
- Long-term API stability guarantees for Fast.com private endpoints.

## User Experience

Default command:

```bash
fast-rs
```

Example output:

```text
Download: 418.7 Mbps
Latency:  23.4 ms
Jitter:   3.8 ms
Server:   nrt20s12.netflix.com
```

JSON output:

```bash
fast-rs --json
```

```json
{
  "download_mbps": 418.7,
  "latency_ms": 23.4,
  "jitter_ms": 3.8,
  "bytes_downloaded": 523375000,
  "duration_seconds": 10.0,
  "connections": 8,
  "latency_samples": [22.8, 23.9, 23.1],
  "server_count": 3,
  "server_host": "nrt20s12.netflix.com"
}
```

## MVP CLI Contract

```text
Usage: fast-rs [OPTIONS]

Options:
  --duration <SECONDS>         Download test duration. Default: 10
  --connections <N>            Concurrent download streams. Default: 8
  --latency-samples <N>        Number of latency samples. Default: 10
  --timeout <SECONDS>          HTTP request timeout. Default: 10
  --json                       Emit machine-readable JSON
  --simple                     Print only the download Mbps value
  --quiet                      Suppress progress and extra text
  --verbose                    Show diagnostic details
  --no-progress                Disable live TTY progress updates
  --api-url <URL>              Override Fast.com speedtest API URL
  --user-agent <STRING>        Override HTTP User-Agent
  -h, --help                   Print help
  -V, --version                Print version
```

`--simple` should prioritize scripting and print only the download Mbps number. It may ignore latency and jitter in output, but the test can still collect them unless a later flag disables them.

## Metric Definitions

### Download Throughput

Download speed is calculated from bytes received across all active download workers during the measured interval:

```text
download_mbps = bytes_downloaded * 8 / duration_seconds / 1_000_000
```

The MVP uses a fixed-duration test. A future version can add adaptive stopping when samples stabilize.

### Latency

Latency is measured using repeated lightweight HTTP requests to one selected test URL or server origin. The MVP reports median latency in milliseconds.

Median is preferred over average because it is less sensitive to transient spikes.

### Jitter

Jitter is measured as the average absolute difference between consecutive latency samples:

```text
jitter = average(abs(sample[n] - sample[n - 1]))
```

This is simple, explainable, and sufficient for the MVP. Future versions can add alternate jitter formulas if needed.

## Test Flow

1. Parse CLI options.
2. Build a configured `reqwest` HTTP client.
3. Fetch Fast.com/Netflix speedtest targets.
4. Select a primary server host for display and latency.
5. Run unloaded latency sampling.
6. Run concurrent download workers for the requested duration.
7. Aggregate metrics into a result model.
8. Render text, simple, or JSON output.
9. Exit with status `0` on success, nonzero on failure.

Latency is measured before the download test in the MVP. Loaded latency can be added later by sampling while downloads are active.

## Architecture

Proposed source layout:

```text
src/
  main.rs
  cli.rs
  config.rs
  fast_api.rs
  latency.rs
  download.rs
  output.rs
  result.rs
  error.rs
```

### `main.rs`

Coordinates the top-level flow:

- Parse args.
- Create config.
- Call Fast.com API client.
- Run latency and download tests.
- Print output.

### `cli.rs`

Defines the `clap` argument model and help text.

### `config.rs`

Converts CLI args into validated runtime configuration. This keeps defaults, validation, and derived settings out of `main.rs`.

### `fast_api.rs`

Owns all Fast.com/Netflix endpoint behavior:

- API URL construction.
- Token or query parameter handling.
- JSON response parsing.
- Speedtest target modeling.

This module is expected to be the most fragile part of the project because Fast.com does not provide a stable public API.

### `latency.rs`

Measures HTTP latency and jitter:

- Runs `N` timed requests.
- Records per-request durations.
- Computes median latency.
- Computes jitter from consecutive samples.

### `download.rs`

Runs concurrent download workers:

- Starts `connections` workers.
- Streams response bodies.
- Counts bytes until the deadline.
- Aggregates total bytes and elapsed time.

Workers should discard response bytes immediately after counting them.

### `output.rs`

Renders result formats:

- Human-readable text
- JSON
- Simple numeric output

### `result.rs`

Defines serializable result structs:

```rust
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
```

## Dependencies

Recommended MVP crates:

```toml
[dependencies]
anyhow = "1"
clap = { version = "4", features = ["derive"] }
futures-util = "0.3"
reqwest = { version = "0.12", features = ["json", "stream", "rustls-tls"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["full"] }
url = "2"
```

Optional after the core is working:

```toml
indicatif = "0.17"
tracing = "0.1"
tracing-subscriber = "0.3"
```

## Error Handling

Use `anyhow` for the MVP. Errors should include enough context to distinguish:

- API discovery failure
- No test URLs returned
- Latency request failure
- Download worker failure
- Invalid CLI configuration
- Timeout

Human output should be concise. Verbose mode can include lower-level details.

## Validation Rules

Suggested limits:

- `duration`: 1 to 300 seconds
- `connections`: 1 to 64
- `latency-samples`: 1 to 100
- `timeout`: 1 to 120 seconds

Invalid values should fail before making network requests.

## Privacy and Network Behavior

The CLI contacts Fast.com/Netflix infrastructure and downloads test data. It does not store results unless the user redirects output or a future `--output` flag is added.

The tool should avoid logging full signed URLs or tokens unless `--verbose` is enabled.

## Future Extensions

- Upload speed test.
- Loaded latency during download.
- Adaptive download duration.
- Per-second sample output.
- CSV output.
- Result history.
- Server selection.
- Alternate backends such as Cloudflare or Ookla-compatible tests.
- Config file for personal defaults.
