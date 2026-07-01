# QA Code Audit: Minimalist Live Terminal UI

Scope: `src/main.rs`, `src/live_ui.rs`, `src/output.rs`, `src/ui.rs`, `src/download.rs`, and `src/upload.rs`.

Verification run:

- `cargo test --no-run` passed.
- `cargo test live_ui` passed: 2 passed.
- `cargo test output` passed: 19 passed.
- `cargo test ui` passed: 9 passed.
- `cargo test progress_updates_and_matches_result_total` passed: 2 passed.
- `cargo test` passed: 63 passed, 2 ignored.

## Findings

### 1. Medium: Live progress is gated on stdout TTY even though it writes to stderr

References:

- `src/live_ui.rs:31-32` decides whether live progress is enabled with `io::stdout().is_terminal()`.
- `src/live_ui.rs:70-72`, `src/live_ui.rs:116-118`, and `src/live_ui.rs:123-125` write status/progress/clear sequences to stderr.
- `src/main.rs:36-41` computes the single `use_live_progress` flag and passes it through all live UI calls.

Reproduction:

1. Run from an interactive terminal with stdout still attached but stderr redirected:
   `fast-rs --duration 10 2>progress.log`
2. Inspect `progress.log`.

Actual:

- Live progress remains enabled because stdout is a TTY.
- ANSI color, carriage return, and clear-line sequences are written to `progress.log`.
- A broken or slow stderr sink can also make `watch_transfer` fail on progress flushing even though stdout is interactive.

Expected:

- Because the live UI writes to stderr, progress should be enabled only when the stream receiving the control sequences is a TTY.
- Redirected stderr should receive plain diagnostics/errors only, not transient terminal control bytes.

Suggested fix direction:

- Gate live progress on `io::stderr().is_terminal()` rather than stdout, or require both stdout and stderr to be TTYs if the intended definition of "interactive run" depends on both streams.
- Add coverage by injecting the terminal detector instead of hard-coding `io::stdout()` inside `should_use_live_progress`.

### 2. Medium: Early discovery or unloaded-latency failures can leave the status line uncleared

References:

- `src/main.rs:75` writes `finding server`.
- `src/main.rs:99` writes `measuring latency`.
- `src/main.rs:273` clears status only after all required network phases have succeeded and the result record has been built.
- `src/live_ui.rs:65-73` writes status with `\r\x1b[2K` but no newline.

Reproduction:

1. Run from an interactive terminal with live progress enabled and force discovery to fail:
   `fast-rs --api-url http://127.0.0.1:1 --timeout 1`
2. Repeat with a target setup that discovers successfully but causes all unloaded latency samples to fail.

Actual:

- The command returns early via `?` before `live_ui::clear_status(use_live_progress)?` runs.
- The transient status text can remain on the terminal line or visually merge with the final error/prompt because status writes do not end with a newline.

Expected:

- Any live status line should be cleared before returning an error, including failures before transfer watching begins.

Suggested fix direction:

- Introduce a small status-line guard that clears on drop when live progress is enabled.
- Alternatively, wrap the main run body so every error path after the first status write calls `clear_status` before returning.
- Add a testable writer/status abstraction; current unit tests cover rendering strings but not cleanup on early errors.

### 3. Low: The first live speed sample can inflate the displayed peak

References:

- `src/live_ui.rs:49-60` creates `tokio::time::interval(TICK_INTERVAL)` and renders on every tick.
- `src/live_ui.rs:108-115` computes Mbps as total bytes divided by elapsed time since renderer creation, then records that value as the peak.
- `src/download.rs:167-173` returns `0.0` only for nonpositive elapsed durations; very small positive durations are still used.

Reproduction:

1. Run a short transfer against a very fast local or cached endpoint in an interactive terminal.
2. Watch the first progress frame and retained `peak` value.

Actual:

- Tokio intervals tick immediately on first poll, so the first render can occur with near-zero elapsed time.
- If any bytes have already been counted, the displayed speed and retained peak can be far above the real interval average.
- Later samples cannot reduce `peak_mbps`.

Expected:

- The first live frame should wait for a real sampling interval or suppress speed calculation until enough elapsed time has passed.
- The displayed "peak" should reflect meaningful samples, not startup scheduling.

Suggested fix direction:

- Start the first render at `Instant::now() + TICK_INTERVAL` with `interval_at`, or skip speed/peak updates until elapsed is at least one tick.
- For "current" speed, track byte deltas between render ticks instead of total bytes divided by total elapsed time; keep the final summary based on aggregate transfer result.
- Add a paused-time unit test that seeds progress before the first tick and verifies the first retained peak is not computed from a near-zero elapsed interval.

## Coverage Notes

- JSON and simple stdout parseability are covered in `src/output.rs`, and full tests pass.
- Transfer progress equality is covered for successful download/upload paths.
- Missing coverage remains around terminal stream selection, status cleanup on error paths, and live-render timing behavior.
