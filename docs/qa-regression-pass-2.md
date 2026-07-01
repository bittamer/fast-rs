# QA Regression Pass 2

Parent goal: second QA loop after fixes in commit `4833241 fix: harden terminal UI edge cases`.

Date: 2026-07-01

Workspace: `/Users/hubbi/projects/fast-rs`

Temp history and capture directory:

```text
/tmp/fast-rs-qa-pass2.zPQf9v
```

No real user history path was used. History-writing checks used only temp files under the directory above.

## Summary

Overall result: pass.

No new bugs were found in the requested second-pass regression classes.

- Pass: redirected stderr with stdout still attached to a TTY no longer receives live progress bytes, ANSI escapes, or carriage returns.
- Pass: empty `history latest --json` emits parseable JSON (`null`).
- Pass: upload plus loaded latency final text labels are direction-specific (`down lat` and `up lat`).
- Pass: JSON and simple output modes remain parseable and undecorated.
- Pass: short default and `--no-progress` runs complete without progress/control bytes in non-TTY capture.
- Pass: `cargo test` completed successfully.

## Commands Run

| Command | Result | Notes |
| --- | --- | --- |
| `cargo test` | Pass | 64 passed, 0 failed, 2 ignored. |
| `./target/debug/fast-rs history latest --json --history-path /tmp/fast-rs-qa-pass2.zPQf9v/empty.jsonl` | Pass | Exit 0; stdout was `null`; stderr empty. |
| `jq -r type /tmp/fast-rs-qa-pass2.zPQf9v/empty-history.out` | Pass | Parsed empty latest output as JSON type `null`. |
| `./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 12 --history --history-path /tmp/fast-rs-qa-pass2.zPQf9v/json-run.jsonl --json` | Pass | Exit 0; stderr empty; wrote one temp history record. |
| `jq -r '[type, (.schema_version\|tostring), (.download.mbps\|type), (.unloaded_latency.latency_ms\|type), (.server_host\|type)] \| @tsv' /tmp/fast-rs-qa-pass2.zPQf9v/json.out` | Pass | Returned `object  2  number  number  string`. |
| `wc -l /tmp/fast-rs-qa-pass2.zPQf9v/json-run.jsonl` | Pass | Returned `1`. |
| `./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 12 --simple` | Pass | Exit 0; stdout matched one numeric value plus newline (`52.6` sampled); stderr empty. |
| `grep -Eq '^[0-9]+([.][0-9]+)?$' /tmp/fast-rs-qa-pass2.zPQf9v/simple.out` | Pass | Simple output was parseable as a bare number. |
| `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 2 --timeout 20 --upload --loaded-latency --loaded-latency-interval 100` | Pass | Exit 0; stderr empty; final output used `down lat` and `up lat`. |
| `./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 12` | Pass | Exit 0 in non-TTY capture; stderr empty; stdout had no ANSI escapes or carriage returns. |
| `./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 1 --timeout 12` | Pass | Exit 0; stderr empty; stdout had no ANSI escapes or carriage returns. |
| `ERR=/tmp/fast-rs-qa-pass2.zPQf9v/redirected-stderr-2.err script -q /dev/null bash -lc './target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 12 2>"$ERR" 1>/dev/tty' </dev/null` | Pass | Exit 0; redirected stderr file was 0 bytes. |
| `node -e 'const fs=require("fs");const s=fs.readFileSync(process.argv[1],"utf8");console.log(s.includes("\x1b[") ? "yes" : "no")' /tmp/fast-rs-qa-pass2.zPQf9v/redirected-stderr-2.err` | Pass | Returned `no`. |
| `node -e 'const fs=require("fs");const s=fs.readFileSync(process.argv[1],"utf8");console.log(s.includes("\r") ? "yes" : "no")' /tmp/fast-rs-qa-pass2.zPQf9v/redirected-stderr-2.err` | Pass | Returned `no`. |

## Regression Details

### Redirected Stderr With Stdout TTY

Status: pass.

The first-pass repro class was rerun under `script` so the child process had a TTY available, with stdout sent to `/dev/tty` and stderr redirected to a temp file:

```sh
ERR=/tmp/fast-rs-qa-pass2.zPQf9v/redirected-stderr-2.err \
  script -q /dev/null bash -lc './target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 12 2>"$ERR" 1>/dev/tty' </dev/null
```

Result:

```text
EXIT=0
REDIRECTED_STDERR_BYTES=0
HAS_ANSI=no
HAS_CARRIAGE=no
```

### Empty `history latest --json`

Status: pass.

The empty temp history path returned parseable JSON:

```text
null
```

`jq type` returned `null`.

### Upload Plus Loaded Latency Labels

Status: pass.

The final output used direction-specific loaded latency labels:

```text
down       46.5 Mbps
up         67.0 Mbps
latency    56.2 ms  ...  jitter 91.8 ms
down lat   18.0 ms  ...  jitter 18.5 ms
up lat     67.2 ms  ...  jitter 16.9 ms
server   ipv4-c068-osa001-ix.1.oca.nflxvideo.net  targets 5  2026-07-01T01:58:22.315868+00:00
```

### JSON And Simple Parseability

Status: pass.

JSON mode exited 0, wrote no stderr, parsed as an object, and preserved the expected v2 fields. Simple mode exited 0, wrote no stderr, and stdout matched a single numeric value plus newline.

### Short Default And No-Progress Runs

Status: pass.

Both short runs completed with exit 0:

```sh
./target/debug/fast-rs --duration 1 --connections 1 --latency-samples 1 --timeout 12
./target/debug/fast-rs --no-progress --duration 1 --connections 1 --latency-samples 1 --timeout 12
```

In non-TTY capture, both had empty stderr and stdout contained no ANSI escapes or carriage returns.

## Bugs

No bugs were found in this second-pass QA run.
