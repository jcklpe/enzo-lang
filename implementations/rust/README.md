# Rust implementation of Enzo
The [root README](../../README.md) is the language reference. This crate provides a library for loading and evaluating programs and an `enzo` executable for running files and using the REPL.

## Build and run
From this directory, build the executable and run a shared example. Start the REPL by running the executable without a filename. It keeps bindings and closures between submissions and prompts for more input when a function or List spans several lines.

```sh
cargo build --locked --release
./target/release/enzo ../../tests/test-modules/classic-algos.enzo
./target/release/enzo
```

The library exposes `parse` and a persistent `Session`. A host can handle evaluated values, explicit output, test titles, and diagnostics separately. It can stop execution if writing an event fails. The file CLI resolves `@include` paths relative to the file that contains them. See the [active spike](../../docs/active-spikes/rust-interpreter.md) for compatibility decisions.

## Verification
Run these checks from this directory.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
```

Build both executables with `cargo build --locked` and `cargo build --locked --release`. Run the [shared golden runner](../python/run_tests.py) from `implementations/python/` with the Python environment installed using `poetry install`.

```sh
poetry run python run_tests.py --interpreter ../rust/target/debug/enzo
poetry run python run_tests.py --interpreter ../rust/target/debug/enzo --all-standalone
poetry run python run_tests.py --interpreter ../rust/target/release/enzo
poetry run python run_tests.py --interpreter ../rust/target/release/enzo --all-standalone
```

Pass `--interpreter` to check the current language suite. Its default run combines the core fixtures and runs seven isolated comparisons, including named arguments, required typed parameters, and empty and typeless bindings. The standalone flag runs all 30 fixtures with goldens in separate processes. Omit `--interpreter` to check the Python baseline against its original fixtures and the [historical Blueprint golden](../../tests/baselines/e95d72b/blueprints.golden.enzo).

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
