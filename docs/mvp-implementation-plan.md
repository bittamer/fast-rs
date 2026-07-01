# fast-rs MVP Implementation Plan

Status: this is the original MVP implementation plan. The current CLI has since added upload, loaded latency, history, live terminal progress, and compact final text output; see `README.md` for current user-facing behavior.

## MVP Scope

The MVP delivers a Rust CLI that runs:

- Fast.com/Netflix target discovery
- Unloaded HTTP latency test
- HTTP jitter calculation
- Concurrent download speed test
- Text, simple, and JSON output

Upload speed, loaded latency, adaptive stopping, and persistent history are deferred.

## Phase 1: Project Bootstrap

1. Create the Rust binary project in `fast-rs/`.
2. Add dependencies:
   - `anyhow`
   - `clap`
   - `futures-util`
   - `reqwest`
   - `serde`
   - `serde_json`
   - `tokio`
   - `url`
3. Add initial module files:
   - `src/main.rs`
   - `src/cli.rs`
   - `src/config.rs`
   - `src/fast_api.rs`
   - `src/latency.rs`
   - `src/download.rs`
   - `src/output.rs`
   - `src/result.rs`
4. Confirm `cargo run -- --help` works.

Acceptance criteria:

- Project builds.
- CLI help shows all MVP flags.
- No network behavior yet.

## Phase 2: CLI and Configuration

Implement `clap` args:

```text
--duration <SECONDS>
--connections <N>
--latency-samples <N>
--timeout <SECONDS>
--json
--simple
--quiet
--verbose
--no-progress
--api-url <URL>
--user-agent <STRING>
```

Implement config validation:

- Reject zero values.
- Apply upper bounds to avoid accidental abusive tests.
- Resolve default API URL and User-Agent.

Acceptance criteria:

- Invalid args fail before network calls.
- Defaults are visible in help or documented in help text.
- Unit tests cover validation boundaries.

## Phase 3: Fast.com Target Discovery

Implement `fast_api.rs`:

1. Build the Fast.com/Netflix speedtest API request.
2. Parse returned download targets.
3. Normalize targets into a local struct:

```rust
pub struct SpeedtestTarget {
    pub url: Url,
    pub host: Option<String>,
}
```

4. Return a non-empty target list or a clear error.

Notes:

- Keep all endpoint details in this module.
- Expect this phase to require inspecting current Fast.com network behavior.
- Do not spread token or query-shape knowledge across the app.

Acceptance criteria:

- Integration-style test can parse a saved fixture.
- Live discovery returns at least one target on a working network.
- Error message is clear when no targets are returned.

## Phase 4: Latency and Jitter

Implement `latency.rs`:

1. Select the first target as the latency target.
2. Send `latency_samples` lightweight HTTP requests.
3. Measure elapsed time for each request.
4. Compute median latency.
5. Compute jitter as average absolute delta between consecutive samples.

Implementation detail:

- Prefer `HEAD` first if the target supports it.
- Fall back to a small ranged `GET` if `HEAD` is rejected or unreliable.
- Use the configured timeout.

Acceptance criteria:

- Returns sample vector, median latency, and jitter.
- Handles individual failed samples with a sensible policy.
- Fails if all samples fail.
- Unit tests cover median and jitter calculations.

Suggested failed-sample policy:

- For MVP, ignore failed samples if at least one sample succeeds.
- If fewer than half of samples succeed, return a warning in verbose output later.
- If no samples succeed, fail the latency phase.

## Phase 5: Download Speed Test

Implement `download.rs`:

1. Start `connections` async workers.
2. Assign targets round-robin across workers.
3. Stream response bytes with `reqwest`.
4. Count bytes until the duration deadline.
5. Aggregate total bytes and actual elapsed time.
6. Compute Mbps.

Important behavior:

- Workers should stop promptly at the deadline.
- Workers should discard chunks after counting.
- The test should tolerate one worker failing if other workers receive data.
- The phase should fail if no bytes are received.

Acceptance criteria:

- Reports bytes downloaded and elapsed seconds.
- Mbps calculation is unit-tested.
- Handles connection count greater than target count.
- Does not store response bodies in memory.

## Phase 6: Output Rendering

Implement `output.rs` and `result.rs`:

Text output:

```text
Download: 418.7 Mbps
Latency:  23.4 ms
Jitter:   3.8 ms
Server:   nrt20s12.netflix.com
```

Simple output:

```text
418.7
```

JSON output:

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

Acceptance criteria:

- `--json` emits valid JSON only.
- `--simple` emits only one numeric value and newline.
- `--quiet` suppresses progress and nonessential text.
- `--verbose` can print diagnostics to stderr without corrupting JSON.

## Phase 7: End-to-End Wiring

Implement `main.rs` orchestration:

1. Parse args.
2. Validate config.
3. Create HTTP client.
4. Discover targets.
5. Measure latency and jitter.
6. Measure download speed.
7. Build `TestResult`.
8. Render output.

Acceptance criteria:

- `cargo run --` prints all three MVP metrics.
- `cargo run -- --json` prints parseable JSON.
- `cargo run -- --simple` prints only Mbps.
- Nonzero exit on unrecoverable network/API failure.

## Phase 8: Verification

Run:

```bash
cargo fmt
cargo clippy --all-targets --all-features
cargo test
cargo run --
cargo run -- --json
cargo run -- --simple
```

Manual checks:

- Compare rough download result with Fast.com in browser.
- Confirm latency and jitter are plausible.
- Confirm output is stable when redirected to a file.
- Confirm Ctrl-C exits promptly.

## Initial Work Breakdown

Suggested order of implementation:

1. Bootstrap project and CLI flags.
2. Add result structs and output rendering.
3. Implement metric math helpers with tests.
4. Implement Fast.com target discovery with fixture parsing.
5. Implement latency sampling.
6. Implement download workers.
7. Wire the full command path.
8. Add end-to-end manual verification notes.

## Risk Register

### Fast.com API Changes

Risk: Fast.com uses private endpoints that may change.

Mitigation:

- Keep API details isolated in `fast_api.rs`.
- Support `--api-url` as an escape hatch.
- Use fixture tests to make parser changes safe.

### Inaccurate Latency from Download URLs

Risk: Download object URLs may not behave like ideal latency endpoints.

Mitigation:

- Prefer `HEAD`.
- Fall back to ranged `GET`.
- Measure multiple samples and report median.

### Underreported Download Speed

Risk: Too few connections or too short a duration can underreport fast links.

Mitigation:

- Default to 8 connections and 10 seconds.
- Allow `--connections` and `--duration` tuning.

### Overuse of Network Data

Risk: Long duration or high connection count can consume more data than expected.

Mitigation:

- Apply upper bounds.
- Document defaults.
- Keep MVP defaults conservative.

## Definition of Done

The MVP is done when:

- A user can build a release binary with `cargo build --release`.
- Running `fast-rs` reports download speed, latency, and jitter.
- JSON and simple output modes work.
- Tests cover config validation, metric calculations, and output serialization.
- The Fast.com-specific code is contained in one module.
- Known limitations are documented.
