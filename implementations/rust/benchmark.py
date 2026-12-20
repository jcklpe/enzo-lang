#!/usr/bin/env python3
"""Compare the Rust and Python Enzo CLI and in-process engine timings."""
import argparse
import contextlib
import io
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

RUST = Path(__file__).resolve().parent
PYTHON = RUST.parent / "python"
WORKLOADS = {
    "loop-and-list": """\
$values: [2, 4, 6, 8];
$total: 0;
$repeat: 0;
Loop while $repeat is less than COUNT, (
    Loop for $value in $values, (
        $total + $value :> $total;
    );
    $repeat + 1 :> $repeat;
);
$total;
""",
    "closure-and-text": """\
new-renderer: (
    param $prefix: "";
    $calls: 0;
    return(@(
        param $number: 0;
        $calls + 1 :> $calls;
        return("<$prefix> <$number> (<$calls>)");
    ));
);
$render: new-renderer("item");
$repeat: 0;
$last: "";
Loop while $repeat is less than COUNT, (
    $render($repeat) :> $last;
    $repeat + 1 :> $repeat;
);
$last;
""",
}


def cli_ms(command, path, runs):
    timings = []
    for _ in range(runs):
        start = time.perf_counter()
        subprocess.run([str(command), str(path)], cwd=PYTHON, stdout=subprocess.DEVNULL, check=True)
        timings.append((time.perf_counter() - start) * 1000)
    return statistics.median(timings)


def python_engine(path, repeats):
    sys.path.insert(0, str(PYTHON))
    from src.enzo_parser.parser import parse_program
    from src.evaluator import _env, _initialize_builtin_variants, eval_ast

    source = Path(path).read_text()
    start = time.perf_counter()
    for _ in range(repeats):
        parse_program(source)
    parse_ms = (time.perf_counter() - start) * 1000 / repeats
    program = parse_program(source)
    sink = io.StringIO()
    with contextlib.redirect_stdout(sink):
        start = time.perf_counter()
        for _ in range(repeats):
            _env.clear()
            _initialize_builtin_variants()
            for statement in program.statements:
                eval_ast(statement, value_demand=True)
        eval_ms = (time.perf_counter() - start) * 1000 / repeats
    print(f"{parse_ms:.6f} {eval_ms:.6f}")


def capture(command, *args, cwd=PYTHON):
    return subprocess.check_output([str(command), *map(str, args)], cwd=cwd, text=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=9)
    parser.add_argument("--iterations", type=int, default=2000)
    parser.add_argument("--engine-runs", type=int, default=5)
    parser.add_argument("--python-engine", nargs=2, metavar=("SOURCE", "REPEATS"), help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.python_engine:
        path, repeats = args.python_engine
        python_engine(path, int(repeats))
        return
    if min(args.runs, args.iterations, args.engine_runs) < 1:
        parser.error("repeat counts and iterations must be positive")

    subprocess.run(["cargo", "build", "--release", "--bin", "enzo", "--example", "measure_engine"], cwd=RUST, check=True)
    python = Path(capture("poetry", "env", "info", "--executable").strip())
    python_cli = python.with_name("enzo")
    rust = RUST / "target" / "release"
    print(f"{platform.platform()} | {capture(python, '--version').strip()} | {capture('rustc', '--version', cwd=RUST).strip()}")
    print(f"{args.iterations} iterations per workload, {args.runs} CLI runs, {args.engine_runs} engine runs")
    print("workload          phase          Python ms     Rust ms    ratio")

    def show(name, phase, py, rs):
        print(f"{name:17} {phase:13} {py:10.3f} {rs:11.3f} {py / rs:7.2f}x")

    with tempfile.TemporaryDirectory(prefix="enzo-benchmark-") as directory:
        path = Path(directory) / "workload.enzo"
        path.write_text("42;\n")
        if capture(python_cli, path) != capture(rust / "enzo", path):
            raise RuntimeError("startup workload output differs")
        show("one expression", "startup+run", cli_ms(python_cli, path, args.runs), cli_ms(rust / "enzo", path, args.runs))

        for name, source in WORKLOADS.items():
            path.write_text(source.replace("COUNT", str(args.iterations)))
            py_output = capture(python_cli, path)
            rs_output = capture(rust / "enzo", path)
            if py_output != rs_output or not rs_output.strip() or "error:" in rs_output:
                raise RuntimeError(f"{name} output differs or contains a diagnostic:\nPython: {py_output}\nRust: {rs_output}")
            show(name, "file+startup", cli_ms(python_cli, path, args.runs), cli_ms(rust / "enzo", path, args.runs))
            py_parse, py_eval = map(float, capture(python, __file__, "--python-engine", path, args.engine_runs).split())
            rs_parse, rs_eval = map(float, capture(rust / "examples" / "measure_engine", path, args.engine_runs).split())
            show(name, "parse", py_parse, rs_parse)
            show(name, "evaluate", py_eval, rs_eval)


if __name__ == "__main__":
    main()
