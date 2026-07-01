# fast-rs

`fast-rs` is a Rust CLI for measuring internet connection quality using Fast.com/Netflix-style speed test infrastructure.

It reports download throughput, optional upload throughput, unloaded latency, optional loaded latency, jitter, server details, and can save successful runs to persistent local history. Interactive terminal runs show live transfer progress by default, then print a compact final summary. Output is also available as JSON or as a simple numeric value for scripts.

## Quick Start

Run from this checkout:

```bash
cargo run --
```

Install locally:

```bash
cargo install --path .
fast-rs
```

Run a shorter smoke test:

```bash
fast-rs --duration 1 --connections 2 --latency-samples 3
```

Run the default download-only test:

```bash
fast-rs
```

Run download and upload:

```bash
fast-rs --upload
```

Measure loaded latency while transfers are active:

```bash
fast-rs --upload --loaded-latency
```

Save a successful run to history:

```bash
fast-rs --history
fast-rs history latest
```

Emit JSON:

```bash
fast-rs --json
```

Print only the download speed:

```bash
fast-rs --simple
```

## Features

- Versioned v2 result schema with timestamped, direction-aware metrics
- Download throughput using concurrent Fast.com/Netflix transfer targets
- Upload throughput using streamed HTTP `POST` bodies
- Unloaded HTTP latency and jitter before transfer load starts
- Loaded latency during download and/or upload load
- Optional download-only, upload-only, and combined test modes
- Persistent JSONL history with list, latest, clear, and path commands
- Live terminal transfer progress for default text runs
- Compact text, JSON, and simple output modes
- Configurable duration, connection count, latency sampling, timeouts, API URL, and User-Agent

## Usage

```text
Usage: fast-rs [OPTIONS] [COMMAND]

Commands:
  history  Inspect or manage saved test history
  help     Print this message or the help of the given subcommand(s)

Options:
      --duration <SECONDS>            Transfer test duration in seconds [default: 10]
      --connections <N>               Number of concurrent transfer streams [default: 8]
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
      --loaded-latency-interval <MS>  Interval between loaded latency samples in milliseconds [default: 500]
      --history                       Save successful test result to history
      --history-path <PATH>           Override history file path
      --api-url <URL>                 Override Fast.com speedtest API URL
      --user-agent <STRING>           Override HTTP User-Agent
  -h, --help                          Print help
  -V, --version                       Print version
```

History commands:

```text
Usage: fast-rs history [OPTIONS] <COMMAND>

Commands:
  list    List saved test results
  latest  Print the latest saved test result
  clear   Clear saved test history
  path    Print the resolved history path
  help    Print this message or the help of the given subcommand(s)

Options:
      --history-path <PATH>  Override history file path
  -h, --help                 Print help
```

## What The Command Does

For a test run, `fast-rs`:

1. Parses and validates CLI options.
2. Builds a configured HTTP client.
3. Fetches Fast.com/Netflix speed test targets.
4. Uses the first target for unloaded latency sampling.
5. Runs download workers unless `--no-download` is set.
6. Runs upload workers when `--upload` is set.
7. Samples loaded latency during download and/or upload when `--loaded-latency` is set.
8. Aggregates metrics into a v2 result record.
9. Saves the result when `--history` is set.
10. Prints compact text, JSON, or simple output.

During interactive text runs, transfer phases also render a single live progress line with current speed, a small sparkline, and peak speed. The final summary uses compact bars/sparklines and color when stdout is an interactive terminal. Live progress is written to stderr and is disabled automatically for JSON, simple, quiet, no-progress, and redirected or non-TTY output streams.

History subcommands read or mutate the history file directly and do not perform network tests.

## Metrics

Download speed is calculated from all bytes received by all download workers during the measured interval:

```text
download_mbps = bytes_downloaded * 8 / duration_seconds / 1_000_000
```

Upload speed is calculated from bytes yielded by streamed HTTP `POST` request bodies during the measured interval:

```text
upload_mbps = bytes_uploaded * 8 / duration_seconds / 1_000_000
```

Unloaded latency is measured before transfer load starts. `fast-rs` tries `HEAD` first and falls back to a ranged `GET` request when needed. The reported latency is the median successful sample in milliseconds.

Loaded latency is measured while transfer workers are active. If download and upload are both enabled, loaded download latency and loaded upload latency are measured and reported separately.

Jitter is the average absolute difference between consecutive successful latency samples:

```text
jitter = average(abs(sample[n] - sample[n - 1]))
```

Failed latency samples are ignored when at least one sample succeeds. If all required latency samples fail, the command exits with an error.

## Output Modes

Default interactive terminal output shows live progress during transfer phases:

```text
  down  418.7 Mbps  ⣀⣄⣤⣦⣶⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿  peak 472.2
```

The live line is cleared before the final compact summary is printed. In an interactive terminal, labels, values, and charts are colored; redirected output remains plain text.

Download-only final output:

```bash
fast-rs
```

```text
down      418.7 Mbps  ████████████████████
latency    23.4 ms  ⣀⣀⣀⣄⣄⣄⣿⣿⣿⣄⣄⣄⣄⣄⡀⡀⡀⡀⡀  jitter  3.8 ms
server   nrt20s12.netflix.com  targets 3  2026-05-05T10:15:30+00:00
```

Upload plus loaded latency final output:

```bash
fast-rs --upload --loaded-latency
```

```text
down      418.7 Mbps  ████████████████████
up         42.1 Mbps  ██░░░░░░░░░░░░░░░░░░
latency    23.4 ms  ⣀⣀⣀⣄⣄⣄⣿⣿⣿⣄⣄⣄⣄⣄⡀⡀⡀⡀⡀  jitter  3.8 ms
down lat   96.2 ms  ⠀⠀⠀⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣶⣶⣶  jitter 11.5 ms
up lat     84.7 ms  ⠀⠀⠀⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣶⣶⣶  jitter  9.9 ms
server   nrt20s12.netflix.com  targets 3  2026-05-05T10:15:30+00:00
```

JSON output:

```bash
fast-rs --upload --loaded-latency --json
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

`--json` and `--simple` cannot be used together. `--simple` is currently download-only and cannot be combined with `--upload`, because simple mode does not yet have a field selector. Live progress is disabled in both modes. Verbose diagnostics are written to stderr, so JSON and simple stdout remain parseable.

No-progress and non-TTY behavior:

```bash
fast-rs --no-progress
fast-rs > result.txt
fast-rs --quiet
```

`--no-progress` keeps the compact final text output but disables the live line. When stdout is not a TTY, such as with `> result.txt`, live progress and color are disabled automatically and the redirected file contains only the plain final summary. `--quiet` also disables live progress and suppresses nonessential text.

## Result Schema

`schema_version` is currently `2`.

Top-level fields:

- `schema_version`: result schema version.
- `timestamp`: UTC timestamp serialized as RFC 3339.
- `download`: download throughput object, or `null` for upload-only runs.
- `upload`: upload throughput object, or `null` when upload was not requested.
- `unloaded_latency`: latency summary collected before transfer load.
- `loaded_download_latency`: latency summary collected during download load, or `null`.
- `loaded_upload_latency`: latency summary collected during upload load, or `null`.
- `server_count`: number of Fast.com/Netflix targets discovered.
- `server_host`: primary server hostname, or `null` if unavailable.

Throughput fields:

- `mbps`: megabits per second.
- `bytes`: transferred bytes counted by the test.
- `duration_seconds`: measured duration in seconds.
- `connections`: configured worker count.

Latency summary fields:

- `latency_ms`: median successful latency sample.
- `jitter_ms`: jitter across successful samples.
- `samples`: successful sample values in milliseconds.
- `attempted_samples`: number of attempted samples.
- `failed_samples`: number of failed samples.

## Options

### `--duration <SECONDS>`

Sets how long each throughput direction runs. Default: `10`.

The value must be greater than zero and no more than `300`.

### `--connections <N>`

Sets the number of concurrent transfer workers. Default: `8`.

Workers are assigned discovered targets round-robin, so the connection count may be greater than the number of returned targets. The value must be greater than zero and no more than `64`.

### `--latency-samples <N>`

Sets how many unloaded HTTP latency samples to collect before transfer tests. Default: `10`.

The value must be greater than zero and no more than `1000`.

### `--timeout <SECONDS>`

Sets the HTTP request timeout used for target discovery and latency requests. Default: `10`.

The value must be greater than zero and no more than `120`.

### `--json`

Prints only the test result as pretty JSON. Live progress is disabled so stdout remains valid JSON.

### `--simple`

Prints only the download Mbps value and a trailing newline. This is intended for scripts.

This cannot currently be combined with `--upload`, because simple mode does not yet have a field selector.

Live progress is disabled so stdout remains one numeric value.

### `--quiet`

Suppresses live progress and nonessential text.

### `--verbose`

Prints diagnostic information to stderr, including configuration, discovery, and test phase details. It cannot be combined with `--quiet`.

### `--no-progress`

Disables live terminal progress updates while keeping the final compact text summary.

### `--upload`

Runs an upload speed test after the download test. Upload reuses discovered Fast.com/Netflix speedtest targets and sends streamed HTTP `POST` requests with `application/octet-stream` bodies.

### `--no-download`

Skips the download speed test. This must be combined with `--upload`.

### `--loaded-latency`

Measures latency while transfer load is active. If download and upload are both enabled, `fast-rs` measures loaded download latency during the download phase and loaded upload latency during the upload phase.

### `--loaded-latency-interval <MS>`

Sets the interval between loaded latency samples. Default: `500`.

The value must be at least `100` and no more than `10000`.

### `--history`

Saves the successful test result to persistent history after the run completes. History is stored as JSON Lines, with one v2 result record per line.

`--history` is for test runs only and cannot be combined with `history` subcommands.

### `--history-path <PATH>`

Overrides the persistent history file path. This option can be used when saving a run and with `history` subcommands.

By default, history is stored in the platform data directory selected by the operating system. Use `fast-rs history path` to print the resolved path for the current machine.

### `--api-url <URL>`

Overrides the Fast.com speed test discovery endpoint. The URL must use `http` or `https`.

This is mostly an escape hatch for development or for adapting to Fast.com endpoint changes.

### `--user-agent <STRING>`

Overrides the HTTP User-Agent. The value cannot be empty.

## History

History is append-only JSONL storage by default. Missing history files are treated as empty history.

Save a successful test result:

```bash
fast-rs --history
```

Save to a specific history file:

```bash
fast-rs --history --history-path ./fast-rs-history.jsonl
```

Print the active history path:

```bash
fast-rs history path
```

List saved results:

```bash
fast-rs history list
```

Example list output:

```text
time                    down          up      lat  server
2026-05-05 10:15  418.7 mbps   42.1 mbps  23.4 ms  nrt20s12.netflix.com
```

List saved results as JSON:

```bash
fast-rs history list --json
```

Print the latest saved result:

```bash
fast-rs history latest
```

Print the latest saved result as JSON:

```bash
fast-rs history latest --json
```

Clear saved history:

```bash
fast-rs history clear --yes
```

`history clear` requires `--yes` so an accidental command does not erase saved records. Clearing truncates or creates the configured history file.

Use an isolated history file for a script:

```bash
fast-rs --history --history-path ./nightly-history.jsonl
fast-rs history list --json --history-path ./nightly-history.jsonl
```

## Examples

Run the default 10-second download test:

```bash
fast-rs
```

Run the default test without the live progress line:

```bash
fast-rs --no-progress
```

Redirect output without live progress:

```bash
fast-rs > result.txt
```

Run a 30-second test with 16 connections:

```bash
fast-rs --duration 30 --connections 16
```

Collect more unloaded latency samples:

```bash
fast-rs --latency-samples 25
```

Run download and upload:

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

Sample loaded latency more often:

```bash
fast-rs --loaded-latency --loaded-latency-interval 250
```

Use JSON in a script:

```bash
fast-rs --json | jq '.download.mbps'
```

JSON output is script-safe: live progress is disabled and diagnostics from `--verbose` go to stderr.

Read upload speed from JSON:

```bash
fast-rs --upload --json | jq '.upload.mbps'
```

Read loaded latency from JSON:

```bash
fast-rs --upload --loaded-latency --json | jq '.loaded_upload_latency.latency_ms'
```

Use simple mode in a shell variable:

```bash
download_mbps="$(fast-rs --simple)"
```

Simple output is script-safe: stdout contains one numeric download Mbps value and a newline.

Show diagnostics without corrupting JSON output:

```bash
fast-rs --json --verbose > result.json
```

Save a run and inspect it later:

```bash
fast-rs --history
fast-rs history latest
```

## Exit Behavior

The command exits with status `0` when the requested test or history command succeeds.

It exits nonzero when it cannot complete a required phase, including:

- Invalid CLI configuration
- Fast.com target discovery failure
- No targets returned
- All unloaded latency samples failing
- All requested loaded latency samples failing
- Download workers receiving no bytes
- Upload workers uploading no bytes
- HTTP timeout or network failure that prevents a required result
- Malformed history records
- `history clear` without `--yes`

## Development

Run the verification checks:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features
cargo test
```

Run focused history tests:

```bash
cargo test history::tests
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

Short live upload and loaded-latency smoke test:

```bash
cargo run -- --duration 1 --connections 2 --latency-samples 3 --upload --loaded-latency
```

Short live smoke test that writes to an isolated history file:

```bash
tmp="$(mktemp -d)"
cargo run -- --duration 1 --connections 2 --latency-samples 3 --history --history-path "$tmp/history.jsonl"
cargo run -- history latest --json --history-path "$tmp/history.jsonl"
cargo run -- history clear --yes --history-path "$tmp/history.jsonl"
```

## License

`fast-rs` is licensed under the GNU General Public License v3.0 only. See [LICENSE](LICENSE).

## Limitations

Fast.com uses private endpoints, not a stable public API. If that endpoint changes, target discovery, upload behavior, or latency probing may fail until the Fast.com-specific modules are updated.

The current app does not implement ICMP ping, adaptive stopping, field-selectable simple output, or a separate bufferbloat score beyond loaded latency reporting.
