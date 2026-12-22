# Security baseline

Recorded on branch `security-layer` from commit `7984535`, before any security-layer change.
Machine: Linux x86_64, Python 3.12.3. Not a Windows desktop.

## Python suite

```text
.venv/bin/python -m pytest -p no:cacheprovider
5207 passed, 49 skipped in 542.28s
```

## Ruff

```text
.venv/bin/ruff check .
All checks passed!
```

## Rust

`make test-windows` equivalent:

```text
cargo test --locked --manifest-path clients/Cargo.toml -p airborne-windows
88 passed
```

`make test-clients` / workspace lib tests:

```text
airborne-client-core owner::tests::proofs_are_the_brains_proofs FAILED
left:  ec797875dba13af8519bdd42b93af362d89d18f6823ae3cb93895370869bd137
right: 414478ee5e3b3849c5c20943ae231d5df63f434a806eda17eb925f534425b349
```

This failure is already present at `7984535`. The Rust proof string was renamed to `airborne owner app`, while the stored Python hashes still match the previous prefix. It is not caused by the security layer. The existing test was not edited.

Windows desktop end-to-end tests in `clients/windows/tests/e2e_windows.rs` did not run here. They need a real Windows desktop.

## Speed

```text
.venv/bin/python scripts/bench_speed.py --runs 5
```

| scenario | endpoint p50 / p95 | feedback p50 / p95 | pointer p50 / p95 | action p50 / p95 | answer p50 / p95 | done p50 / p95 | success |
|---|---:|---:|---:|---:|---:|---:|---:|
| search | 520 / 521 | 819 / 852 | 2144 / 2190 | 2165 / 2211 | - | 3143 / 3189 | 5/5 |
| answer | 521 / 521 | 821 / 863 | - | - | 2201 / 2256 | 2643 / 2698 | 5/5 |
| scroll | 541 / 541 | 856 / 876 | 856 / 876 | 876 / 897 | - | 927 / 929 | 5/5 |
| find | 501 / 501 | 808 / 837 | - | 2011 / 2116 | - | 3914 / 4018 | 5/5 |
| click | 501 / 501 | 807 / 841 | 2064 / 2217 | 2486 / 2639 | - | 2974 / 3197 | 5/5 |

The benchmark printed websocket handshake noise for HEAD probes. Every scenario still finished 5/5.

## After the security layer

| Check | Result |
| --- | --- |
| Private data in a real Windows screenshot (`windows-latest`, 1024x768) | black in every frame; ordinary text and the button still visible |
| Whole capture, nothing changed | 45 to 85 ms |
| Whole capture, two new windows on screen | about 195 ms (the goal was 150 ms added) |
| First picture of a session | 0.3 to 1.1 s |
| Text filter, one planner turn (10,000 characters) | about 8 ms |
| `scripts/bench_speed.py --runs 3`, medians before / after | search 2993 / 2991, answer 2350 / 2350, scroll 930 / 930, find 3880 / 3884, click 2984 / 2982 ms |

The `airborne owner` test that failed above passes now: its two expected values
still came from before the rename. Not measured: a 1080p or 4K desktop, and a
real model.
