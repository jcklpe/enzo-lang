# Rust implementation of Enzo
The [root README](../../README.md) is the language reference. This crate provides a library for loading and evaluating programs and an `enzo` executable for running files and using the REPL.

## Build and run
From this directory, build the executable and run a shared example. Start the REPL by running the executable without a filename. It keeps bindings and closures between submissions and prompts for more input when a function or List spans several lines.

```sh
cargo build --locked --release
./target/release/enzo ../../tests/test-modules/classic-algos.enzo
./target/release/enzo
```

File execution writes expression output to standard output. It sends the first syntax or runtime diagnostic to standard error, stops execution, and exits with a failure status. The REPL recovers after errors. Use `enzo --transcript file.enzo` to continue after language diagnostics and collect them together with titles and expression output on standard output for golden comparisons.

The library exposes `parse` and a persistent `Session`. A host can handle top-level results, output from expressions inside blocks, test titles, and diagnostics separately. It can stop execution if writing an event fails. The file CLI resolves `@include` paths relative to the file that contains them. See the [active spike](../../docs/active-spikes/rust-interpreter.md) for compatibility decisions.

## Verification
Run formatting, Clippy, and the Rust library’s embedding tests from this directory.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
```

Build both executables with `cargo build --locked` and `cargo build --locked --release`. From the repository root, run the [shared Enzo suite](../../tests/run_tests.py) with Python 3's standard library. It checks behavior visible to Enzo programs and CLI callers. Rust tests cover contracts that require access to the Rust library API, such as how `Session` handles an output callback that returns an error.

```sh
python3 tests/run_tests.py --interpreter implementations/rust/target/debug/enzo --interpreter-arg=--transcript
python3 tests/run_tests.py --interpreter implementations/rust/target/debug/enzo --interpreter-arg=--transcript --all-standalone
python3 tests/run_tests.py
python3 tests/run_tests.py --all-standalone
```

The runner defaults to the release Rust executable. It uses transcript mode for the combined and seven isolated golden comparisons, and checks REPL recovery, include handling, and ordinary file-run failure behavior through the CLI. The standalone flag runs all 30 fixtures with goldens in separate processes. When selecting a custom interpreter, use `--interpreter-arg` for any flags it needs to emit the fixture transcript. The [archived Python suite](../python/run_tests.py) uses the fixtures and goldens from `e95d72b`.

## Benchmarks
From the repository root, run the benchmark with the Poetry environment installed in `implementations/python/`.

```sh
python3 implementations/rust/benchmark.py --runs 9 --iterations 2000 --engine-runs 5
```

The script compares both executables on identical input and checks that their output agrees. CLI timings include process startup and file I/O. In-process parse and evaluation timings exclude startup, and evaluation consumes a program parsed before timing begins. CLI timings are medians, and in-process figures are averages over the configured runs. The workloads exercise nested loops over Lists and a stateful closure that interpolates Text.

### Release results
Measured on an Apple M1 Pro with macOS 15.5, Python 3.13.2, and Rust 1.100.0. The Python interpreter code is the `e95d72b` baseline. Times are in milliseconds.

| Workload | Phase | Python | Rust |
| --- | --- | ---: | ---: |
| One expression | Startup and execution | 109.935 | 2.357 |
| Loop and List | File and startup | 194.193 | 6.695 |
| Loop and List | Parse | 0.328 | 0.025 |
| Loop and List | Evaluate | 87.909 | 5.907 |
| Closure and Text | File and startup | 223.339 | 5.018 |
| Closure and Text | Parse | 0.486 | 0.011 |
| Closure and Text | Evaluate | 109.829 | 2.574 |

macOS `sample` showed repeated allocation and hashing during variable lookup and call-scope creation. The runtime now borrows already-qualified names, gets the binding in one lookup per scope, and reuses the storage of expired scopes. For the 200,000-iteration Closure and Text workload, average in-process evaluation fell from 380 ms to 280 ms over 40 runs. The Rust measurement executable is [measure_engine.rs](examples/measure_engine.rs), and the Enzo workloads are in [benchmark.py](benchmark.py).
