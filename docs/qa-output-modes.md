# QA: Output Modes and Script Safety

Date: 2026-07-01
Owner: output mode regression and script-safety QA
Scope: minimalist live terminal UI behavior across JSON, simple, default text, `--quiet`, `--no-progress`, redirected/non-TTY behavior, and stdout/stderr separation.

## Summary

Found 1 bug.

- Medium: live UI writes ANSI/carriage-return progress frames into redirected stderr when stdout is still a TTY.

No other output-mode regressions were found in the exercised cases. JSON and simple output remained parseable and undecorated on stdout. Verbose diagnostics stayed on stderr. Default text output remained undecorated when stdout was non-TTY or redirected. `--quiet`, `--no-progress`, `--json`, and `--simple` all suppressed live UI output in the redirected-stderr repro setup.

## Commands Run

### Build and Focused Tests

| Command | Result | Notes |
| --- | --- | --- |
| `cargo build` | Pass | Finished dev build successfully. |
| `cargo test output::` | Pass | 18 passed, 0 failed. Covered render text, JSON, simple, compact UI helpers, and history output helpers matched by filter. |
| `cargo test live_ui::` | Pass | 2 passed, 0 failed. Covered script-safe flag gating and transfer line rendering. |
| `cargo test config::` | Pass | 11 passed, 0 failed. Covered output-mode conflicts and `--simple --upload` rejection. |

### Non-TTY / Piped Output Matrix

Ran the compiled binary through a Node `spawnSync` harness with piped stdout/stderr:

```sh
node <<'NODE'
const { spawnSync } = require('node:child_process');
const bin = './target/debug/fast-rs';
const base = ['--duration','1','--connections','1','--latency-samples','1','--timeout','8'];
const cases = [
  ['default-text', [...base]],
  ['json', [...base, '--json']],
  ['simple', [...base, '--simple']],
  ['quiet', [...base, '--quiet']],
  ['no-progress', [...base, '--no-progress']],
  ['json-upload', [...base, '--json', '--upload']],
  ['simple-upload-rejected', [...base, '--simple', '--upload']],
  ['json-simple-rejected', [...base, '--json', '--simple']],
];
for (const [name, args] of cases) {
  const r = spawnSync(bin, args, { encoding: 'utf8', timeout: 30000, maxBuffer: 10 * 1024 * 1024 });
  /* checked stdout parseability/decoration and stderr byte counts */
}
NODE
```

| Case | Result | Observed |
| --- | --- | --- |
| default text | Pass | Exit 0, stdout contained compact summary, stderr empty, no ANSI/carriage returns in stdout. |
| `--json` | Pass | Exit 0, stdout parsed as JSON, stderr empty, no ANSI/carriage returns in stdout. |
| `--simple` | Pass | Exit 0, stdout matched one numeric value plus newline, stderr empty, no ANSI/carriage returns in stdout. |
| `--quiet` | Pass | Exit 0, stdout contained compact summary, stderr empty, no ANSI/carriage returns in stdout. |
| `--no-progress` | Pass | Exit 0, stdout contained compact summary, stderr empty, no ANSI/carriage returns in stdout. |
| `--json --upload` | Pass | Exit 0, stdout parsed as JSON including upload-capable schema, stderr empty. |
| `--simple --upload` | Pass | Exit 1, stdout empty, stderr contained the expected rejection: `--simple cannot be used with --upload yet; use --json or text output`. |
| `--json --simple` | Pass | Exit 1, stdout empty, stderr contained the expected rejection: `--json and --simple cannot be used together`. |

### Verbose Separation

Ran:

```sh
node <<'NODE'
const { spawnSync } = require('node:child_process');
const bin = './target/debug/fast-rs';
const base = ['--duration','1','--connections','1','--latency-samples','1','--timeout','8','--verbose'];
for (const args of [[...base, '--json'], [...base, '--simple']]) {
  const r = spawnSync(bin, args, { encoding: 'utf8', timeout: 30000, maxBuffer: 10 * 1024 * 1024 });
  /* parsed stdout and checked stderr diagnostics */
}
NODE
```

| Case | Result | Observed |
| --- | --- | --- |
| `--json --verbose` | Pass | stdout parsed as JSON; diagnostics were on stderr only. |
| `--simple --verbose` | Pass | stdout matched one numeric value plus newline; diagnostics were on stderr only. |

### PTY / Live UI Checks

Ran with a PTY:

```sh
./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8
./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 --json
./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 --simple
./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 --quiet
./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 --no-progress
```

| Case | Result | Observed |
| --- | --- | --- |
| default text on PTY | Pass | Live status/progress frames appeared with carriage returns and ANSI, followed by final compact summary. |
| `--json` on PTY | Pass | JSON output was undecorated; no live UI frames observed. |
| `--simple` on PTY | Pass | Simple numeric output was undecorated; no live UI frames observed. |
| `--quiet` on PTY | Pass | Final compact summary printed; no live UI frames observed. |
| `--no-progress` on PTY | Pass | Final compact summary printed; no live UI frames observed. |

### Redirected stdout with stderr still on PTY

Ran:

```sh
./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 | wc -c
```

Result: Pass. Output was only the downstream byte count (`212` in the sampled run). No live status/progress frames were printed to the terminal, confirming live UI is disabled when stdout is non-TTY.

### Redirected stderr with stdout still on PTY

Ran this no-file repro under `script` to keep stdout attached to a PTY while piping stderr into an in-memory checker:

```sh
script -q /dev/null bash -lc './target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 2>&1 1>/dev/tty | node -e "let s=\"\";process.stdin.setEncoding(\"utf8\");process.stdin.on(\"data\",c=>s+=c);process.stdin.on(\"end\",()=>console.log(JSON.stringify({stderrBytes:Buffer.byteLength(s), hasAnsi:/\\x1b\\[/.test(s), hasCarriage:/\\r/.test(s), preview:s.slice(0,300)})))"'
```

Result: Fail. Captured stderr had `stderrBytes: 1632`, `hasAnsi: true`, and `hasCarriage: true`. Preview started with:

```text
\r\x1b[2K  \x1b[2mfinding server\x1b[0m\r\x1b[2K  \x1b[2mmeasuring latency\x1b[0m\r\x1b[2K  down ...
```

Confirmed suppression flags in the same fd setup:

```sh
script -q /dev/null bash -lc 'for flag in --no-progress --quiet --json --simple; do ./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 "$flag" 2>&1 1>/dev/tty | node -e "let s=\"\";process.stdin.setEncoding(\"utf8\");process.stdin.on(\"data\",c=>s+=c);process.stdin.on(\"end\",()=>console.log(process.argv[1]+\" \"+JSON.stringify({stderrBytes:Buffer.byteLength(s),hasAnsi:/\\x1b\\[/.test(s),hasCarriage:/\\r/.test(s)})))" -- "$flag"; done'
```

Result: Pass for each flag. Captured stderr was empty for `--no-progress`, `--quiet`, `--json`, and `--simple`.

## Bug Reports

### BUG-001: Live UI pollutes redirected stderr when stdout is a TTY

Severity: Medium

When stdout is attached to a terminal but stderr is redirected, the live UI still enables and writes terminal control sequences to stderr. This contaminates logs or scripts that capture stderr from otherwise successful default-mode runs.

Reproduction:

1. Build the binary with `cargo build`.
2. From a terminal, run a short default-mode test while redirecting stderr:

   ```sh
   ./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 2>err.log
   ```

3. Inspect `err.log`.

No-file QA reproduction used:

```sh
script -q /dev/null bash -lc './target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 8 2>&1 1>/dev/tty | node -e "let s=\"\";process.stdin.setEncoding(\"utf8\");process.stdin.on(\"data\",c=>s+=c);process.stdin.on(\"end\",()=>console.log(JSON.stringify({stderrBytes:Buffer.byteLength(s), hasAnsi:/\\x1b\\[/.test(s), hasCarriage:/\\r/.test(s), preview:s.slice(0,300)})))"'
```

Expected:

- Successful default-mode runs should not write live terminal control sequences to a redirected stderr stream.
- Since live progress is rendered to stderr, live UI should only enable when the stream it writes to is a terminal, or when both stdout and stderr are terminals.
- `err.log` or the captured stderr pipe should be empty for a non-verbose successful run.

Actual:

- Captured stderr contained 1,632 bytes in the sampled run.
- The captured stream included carriage returns and ANSI escapes such as `\r\x1b[2K`, muted ANSI, bold ANSI, and RGB color ANSI.
- Final stdout summary remained valid, but redirected stderr was polluted by live status/progress frames.

Suspected files/lines:

- `src/live_ui.rs:31-33`: `should_use_live_progress` gates only on `io::stdout().is_terminal()`.
- `src/live_ui.rs:65-83`: status lines are written to stderr.
- `src/live_ui.rs:108-125`: transfer progress and clear frames are written to stderr.
- `src/main.rs:36-41`: live UI enablement is computed once from the stdout-only gate.

Workarounds:

- Use `--no-progress`, `--quiet`, `--json`, or `--simple`.
- In the verified fd setup, each of those flags left redirected stderr empty.
