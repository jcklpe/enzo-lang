#!/usr/bin/env python3
"""Verify the archived Python implementation against its pinned language snapshot."""
import io
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

SCRIPT_DIR = Path(__file__).resolve().parent
PROJECT_DIR = SCRIPT_DIR.parents[1]
BASELINE_REVISION = "e95d72baabe87ae0b00354629da15c07a117efe4"

sys.path.insert(0, str(PROJECT_DIR / "tests"))
from run_tests import (
    BASELINE_COMBINED_MODULES,
    BASELINE_STANDALONE_MODULES,
    parse_arguments,
    run_current,
    run_suite,
)


def main():
    args = parse_arguments("Verify Python against the archived Enzo language snapshot.")
    if args.interpreter:
        if args.interpreter.resolve() == Path(sys.executable).with_name("enzo").resolve():
            print("Use the default command to test the archived Python interpreter.", file=sys.stderr)
            return 2
        # Preserve the previous command for callers that select a current executable explicitly.
        return run_current(args)

    print(f"Python language snapshot: {BASELINE_REVISION[:7]}.")
    try:
        snapshot = subprocess.run(
            ["git", "archive", "--format=zip", BASELINE_REVISION, "tests"],
            cwd=PROJECT_DIR,
            check=True,
            capture_output=True,
        )
    except subprocess.CalledProcessError:
        print(f"The checkout must contain commit {BASELINE_REVISION} to run the archived suite.", file=sys.stderr)
        return 1
    except OSError as error:
        print(error, file=sys.stderr)
        return 1

    with TemporaryDirectory(prefix="enzo-python-baseline-") as folder:
        with ZipFile(io.BytesIO(snapshot.stdout)) as archive:
            archive.extractall(folder)
        return run_suite(
            Path(folder) / "tests",
            ["poetry", "run", "enzo"],
            args,
            BASELINE_COMBINED_MODULES,
            BASELINE_STANDALONE_MODULES,
            SCRIPT_DIR,
        )


if __name__ == "__main__":
    sys.exit(main())
