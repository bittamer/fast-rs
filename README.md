# fast-rs

`fast-rs` is a personal-use Rust CLI for measuring internet connection quality using Fast.com/Netflix-style speed test infrastructure.

The MVP reports:

- Download throughput
- Unloaded HTTP latency
- HTTP jitter

It is built as a single Rust binary, supports text, JSON, and simple numeric output, and keeps Fast.com-specific endpoint behavior isolated so the project is easier to update if that private API changes.

## Quick Start

Build and run:

```bash
cargo run --
```

Example output:

```text
Download: 418.7 Mbps
Latency:  23.4 ms
Jitter:   3.8 ms
Server:   nrt20s12.netflix.com
```

Install locally from this checkout:

```bash
cargo install --path .
fast-rs
```

Run a shorter smoke test:

```bash
fast-rs --duration 1 --connections 2 --latency-samples 3
```

Emit JSON:

```bash
fast-rs --json
```

Print only the download speed:

```bash
fast-rs --simple
```

## Usage

```text
Usage: fast-rs [OPTIONS]

Options:
      --duration <SECONDS>   Download test duration in seconds [default: 10]
      --connections <N>      Number of concurrent download streams [default: 8]
      --latency-samples <N>  Number of latency samples to collect [default: 10]
      --timeout <SECONDS>    HTTP request timeout in seconds [default: 10]
      --json                 Emit machine-readable JSON
      --simple               Print only the download Mbps value
      --quiet                Suppress progress and extra text
      --verbose              Show diagnostic details
      --no-progress          Disable live TTY progress updates
      --api-url <URL>        Override Fast.com speedtest API URL
      --user-agent <STRING>  Override HTTP User-Agent
  -h, --help                 Print help
  -V, --version              Print version
```

## What The Command Does

The command performs these steps:

1. Parses and validates CLI options.
2. Builds a configured HTTP client.
3. Fetches Fast.com/Netflix speed test targets.
4. Uses the first target for unloaded latency sampling.
5. Runs concurrent download workers for the requested duration.
6. Aggregates metrics into one result.
7. Prints text, JSON, or simple output.

## Metrics

Download speed is calculated from all bytes received by all download workers during the measured interval:

```text
download_mbps = bytes_downloaded * 8 / duration_seconds / 1_000_000
```

Latency is measured with repeated lightweight HTTP requests before the download test starts. `fast-rs` tries `HEAD` first and falls back to a ranged `GET` request when needed. The reported latency is the median successful sample in milliseconds.

Jitter is the average absolute difference between consecutive successful latency samples:

```text
jitter = average(abs(sample[n] - sample[n - 1]))
```

Failed latency samples are ignored when at least one sample succeeds. If all latency samples fail, the command exits with an error.

## Output Modes

Default text output:

```bash
fast-rs
```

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

Simple output:

```bash
fast-rs --simple
```

```text
418.7
```

`--json` and `--simple` cannot be used together. Verbose diagnostics are written to stderr, so JSON and simple stdout remain parseable.

## Options

### `--duration <SECONDS>`

Sets how long the download test runs. Default: `10`.

The value must be greater than zero and no more than `300`.

### `--connections <N>`

Sets the number of concurrent download workers. Default: `8`.

Workers are assigned discovered targets round-robin, so the connection count may be greater than the number of returned targets. The value must be greater than zero and no more than `64`.

### `--latency-samples <N>`

Sets how many unloaded HTTP latency samples to collect before the download test. Default: `10`.

The value must be greater than zero and no more than `1000`.

### `--timeout <SECONDS>`

Sets the HTTP request timeout used for target discovery and latency requests. Default: `10`.

The value must be greater than zero and no more than `120`.

### `--json`

Prints only the test result as JSON.

### `--simple`

Prints only the download Mbps value and a trailing newline. This is intended for scripts.

### `--quiet`

Suppresses progress and nonessential text. The current MVP does not print progress, so this mainly reserves the behavior for later progress output.

### `--verbose`

Prints diagnostic information to stderr, including configuration, discovery, and test phase details. It cannot be combined with `--quiet`.

### `--no-progress`

Disables live TTY progress updates. The current MVP does not include progress rendering yet, so this is currently a forward-compatible flag.

### `--api-url <URL>`

Overrides the Fast.com speed test discovery endpoint. The URL must use `http` or `https`.

This is mostly an escape hatch for development or for adapting to Fast.com endpoint changes.

### `--user-agent <STRING>`

Overrides the HTTP User-Agent. The value cannot be empty.

## Examples

Run the default 10-second test:

```bash
fast-rs
```

Run a 30-second test with 16 connections:

```bash
fast-rs --duration 30 --connections 16
```

Collect more latency samples:

```bash
fast-rs --latency-samples 25
```

Use JSON in a script:

```bash
fast-rs --json | jq '.download_mbps'
```

Use simple mode in a shell variable:

```bash
download_mbps="$(fast-rs --simple)"
```

Show diagnostics without corrupting JSON output:

```bash
fast-rs --json --verbose > result.json
```

## Exit Behavior

The command exits with status `0` when the full test succeeds.

It exits nonzero when it cannot complete a required phase, including:

- Invalid CLI configuration
- Fast.com target discovery failure
- No targets returned
- All latency samples failing
- Download workers receiving no bytes
- HTTP timeout or network failure that prevents a required result

## Development

Run the verification checks:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
```

Run the ignored live Fast.com discovery test:

```bash
cargo test live_discovery_returns_targets -- --ignored
```

Short live smoke test:

```bash
cargo run -- --duration 1 --connections 2 --latency-samples 3
```

## Limitations

Fast.com uses private endpoints, not a stable public API. If that endpoint changes, target discovery may fail until `src/fast_api.rs` is updated.

The MVP does not implement upload speed, loaded latency, bufferbloat measurement, ICMP ping, adaptive stopping, or persistent history.
