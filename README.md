# fast-rs

`fast-rs` is a personal-use Rust CLI for measuring internet connection quality using Fast.com/Netflix-style speed test infrastructure.

`fast-rs` reports:

- Download throughput
- Upload throughput
- Unloaded HTTP latency
- Loaded HTTP latency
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

Run download and upload:

```bash
fast-rs --upload
```

## Usage

```text
Usage: fast-rs [OPTIONS] [COMMAND]

Commands:
  history  Inspect or manage saved test history
  help     Print this message or the help of the given subcommand(s)

Options:
      --duration <SECONDS>            Download test duration in seconds [default: 10]
      --connections <N>               Number of concurrent download streams [default: 8]
      --latency-samples <N>           Number of latency samples to collect [default: 10]
      --timeout <SECONDS>             HTTP request timeout in seconds [default: 10]
      --json                          Emit machine-readable JSON
      --simple                        Print only the download Mbps value
      --quiet                         Suppress progress and extra text
      --verbose                       Show diagnostic details
      --no-progress                   Disable live TTY progress updates
      --upload                        Also run upload speed test
      --no-download                   Skip download speed test
      --loaded-latency                Measure latency while transfer load is active
      --loaded-latency-interval <MS>  Interval between loaded latency samples in milliseconds
      --history                       Save successful test result to history
      --history-path <PATH>           Override history file path
      --api-url <URL>                 Override Fast.com speedtest API URL
      --user-agent <STRING>           Override HTTP User-Agent
  -h, --help                          Print help
  -V, --version                       Print version
```

## What The Command Does

The command performs these steps:

1. Parses and validates CLI options.
2. Builds a configured HTTP client.
3. Fetches Fast.com/Netflix speed test targets.
4. Uses the first target for unloaded latency sampling.
5. Runs concurrent download and/or upload workers for the requested duration.
6. Optionally samples latency while download and/or upload load is active.
7. Aggregates metrics into one result.
8. Prints text, JSON, or simple output.

## Metrics

Download speed is calculated from all bytes received by all download workers during the measured interval:

```text
download_mbps = bytes_downloaded * 8 / duration_seconds / 1_000_000
```

Upload speed is calculated from bytes yielded by streamed HTTP POST bodies during the measured interval:

```text
upload_mbps = bytes_uploaded * 8 / duration_seconds / 1_000_000
```

Latency is measured with repeated lightweight HTTP requests before the download test starts. `fast-rs` tries `HEAD` first and falls back to a ranged `GET` request when needed. The reported latency is the median successful sample in milliseconds.

Jitter is the average absolute difference between consecutive successful latency samples:

```text
jitter = average(abs(sample[n] - sample[n - 1]))
```

Failed latency samples are ignored when at least one sample succeeds. If all latency samples fail, the command exits with an error.

Loaded latency is measured while transfer workers are active. Download and upload loaded latency are reported separately when both directions are tested.

## Output Modes

Default text output:

```bash
fast-rs
```

```text
Download: 418.7 Mbps
Upload:   42.1 Mbps
Latency:  23.4 ms
Jitter:   3.8 ms
Loaded Download Latency: 96.2 ms
Loaded Download Jitter:  11.5 ms
Loaded Upload Latency: 84.7 ms
Loaded Upload Jitter:  9.9 ms
Server:   nrt20s12.netflix.com
```

JSON output:

```bash
fast-rs --json
```

```json
{
  "schema_version": 2,
  "timestamp": "2026-05-05T10:15:30Z",
  "download": {
    "mbps": 418.7,
    "bytes": 523375000,
    "duration_seconds": 10.0,
    "connections": 8
  },
  "upload": {
    "mbps": 42.1,
    "bytes": 52625000,
    "duration_seconds": 10.0,
    "connections": 8
  },
  "unloaded_latency": {
    "latency_ms": 23.4,
    "jitter_ms": 3.8,
    "samples": [22.8, 23.9, 23.1],
    "attempted_samples": 3,
    "failed_samples": 0
  },
  "loaded_download_latency": {
    "latency_ms": 96.2,
    "jitter_ms": 11.5,
    "samples": [90.0, 100.0, 98.6],
    "attempted_samples": 3,
    "failed_samples": 0
  },
  "loaded_upload_latency": {
    "latency_ms": 84.7,
    "jitter_ms": 9.9,
    "samples": [80.0, 89.0, 85.1],
    "attempted_samples": 3,
    "failed_samples": 0
  },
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

`--json` and `--simple` cannot be used together. `--simple` is currently download-only and cannot be combined with `--upload`. Verbose diagnostics are written to stderr, so JSON and simple stdout remain parseable.

## Options

### `--duration <SECONDS>`

Sets how long each throughput test runs. Default: `10`.

The value must be greater than zero and no more than `300`.

### `--connections <N>`

Sets the number of concurrent transfer workers. Default: `8`.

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

This currently cannot be combined with `--upload`, because simple mode does not yet have a field selector.

### `--quiet`

Suppresses progress and nonessential text. The current MVP does not print progress, so this mainly reserves the behavior for later progress output.

### `--verbose`

Prints diagnostic information to stderr, including configuration, discovery, and test phase details. It cannot be combined with `--quiet`.

### `--no-progress`

Disables live TTY progress updates. The current MVP does not include progress rendering yet, so this is currently a forward-compatible flag.

### `--upload`

Also runs an upload speed test after the download test. Upload uses streamed HTTP `POST` requests to discovered Fast.com/Netflix speedtest targets.

### `--no-download`

Skips the download speed test. This must be combined with `--upload`.

### `--loaded-latency`

Measures latency while transfer load is active. If download and upload are both enabled, `fast-rs` measures loaded download latency during the download phase and loaded upload latency during the upload phase.

### `--loaded-latency-interval <MS>`

Sets the interval between loaded latency samples. Default: `500`.

### `--history`

Saves the successful test result to persistent history after the run completes. History is stored as JSON Lines, with one result record per line.

### `--history-path <PATH>`

Overrides the persistent history file path. This option can be used when saving a run and with `history` subcommands.

By default, history is stored in the platform data directory selected by the operating system. Use `fast-rs history path` to print the resolved path for the current machine.

### `--api-url <URL>`

Overrides the Fast.com speed test discovery endpoint. The URL must use `http` or `https`.

This is mostly an escape hatch for development or for adapting to Fast.com endpoint changes.

### `--user-agent <STRING>`

Overrides the HTTP User-Agent. The value cannot be empty.

## History

Save a successful test result:

```bash
fast-rs --history
```

Save to a specific history file:

```bash
fast-rs --history --history-path ./fast-rs-history.jsonl
```

List saved results:

```bash
fast-rs history list
```

Example list output:

```text
2026-05-05T10:15:30+00:00  down=418.7 Mbps  up=42.1 Mbps  latency=23.4 ms  server=nrt20s12.netflix.com
```

Print the latest saved result:

```bash
fast-rs history latest
```

Emit history as JSON:

```bash
fast-rs history list --json
fast-rs history latest --json
```

Print the active history path:

```bash
fast-rs history path
```

Clear saved history:

```bash
fast-rs history clear --yes
```

`history clear` requires `--yes` so an accidental command does not erase saved records.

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
fast-rs --json | jq '.download.mbps'
```

Run upload too:

```bash
fast-rs --upload
```

Run upload only:

```bash
fast-rs --upload --no-download
```

Measure loaded latency during download:

```bash
fast-rs --loaded-latency
```

Measure loaded latency during download and upload:

```bash
fast-rs --upload --loaded-latency
```

Use simple mode in a shell variable:

```bash
download_mbps="$(fast-rs --simple)"
```

Show diagnostics without corrupting JSON output:

```bash
fast-rs --json --verbose > result.json
```

Save a run and inspect it later:

```bash
fast-rs --history
fast-rs history latest
```

Use an isolated history file for a script:

```bash
fast-rs --history --history-path ./nightly-history.jsonl
fast-rs history list --json --history-path ./nightly-history.jsonl
```

## Exit Behavior

The command exits with status `0` when the full test succeeds.

It exits nonzero when it cannot complete a required phase, including:

- Invalid CLI configuration
- Fast.com target discovery failure
- No targets returned
- All latency samples failing
- All requested loaded latency samples failing
- Download workers receiving no bytes
- Upload workers uploading no bytes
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

Run the ignored live upload probe:

```bash
cargo test live_upload_probe_accepts_post -- --ignored
```

Short live smoke test:

```bash
cargo run -- --duration 1 --connections 2 --latency-samples 3
```

Short live smoke test that writes to an isolated history file:

```bash
tmp="$(mktemp -d)"
cargo run -- --duration 1 --connections 2 --latency-samples 3 --history --history-path "$tmp/history.jsonl"
cargo run -- history latest --json --history-path "$tmp/history.jsonl"
```

## Limitations

Fast.com uses private endpoints, not a stable public API. If that endpoint changes, target discovery or upload behavior may fail until the Fast.com-specific modules are updated.

The current app does not implement ICMP ping, adaptive stopping, or a separate bufferbloat score beyond loaded latency reporting.
