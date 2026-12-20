#!/usr/bin/env python3
import argparse
import difflib
import re
import subprocess
import sys
from itertools import zip_longest
from pathlib import Path
from tempfile import NamedTemporaryFile

from src.color_helpers import color_actual_header, color_error, color_expected_header, color_info

# Use these for diff output instead of '+' and '-'
EXPECTED_MARK = '✔'
ACTUAL_MARK = '✖'

SCRIPT_DIR = Path(__file__).resolve().parent
TEST_DIR = SCRIPT_DIR.parents[1] / "tests"
BASELINE_GOLDEN_DIR = TEST_DIR / "baselines" / "e95d72b"

# Block delimiter for titles
DELIM_RE = re.compile(r'^//= *(.*)$', re.MULTILINE)

def split_blocks(text):
    matches = list(DELIM_RE.finditer(text))
    if not matches:
        # Fallback: no block delimiters found, return the whole file as one unnamed block
        return [(None, text.splitlines())]
    preamble = text[:matches[0].start()]
    blocks = [(None, preamble.splitlines())] if preamble.strip() else []
    for i, match in enumerate(matches):
        start = match.end()
        end = matches[i+1].start() if i+1 < len(matches) else len(text)
        title = match.group(1).strip()
        # Get block lines (without the //= line itself)
        lines = text[start:end].splitlines()
        # Remove blank lines at the start (if any)
        while lines and lines[0].strip() == "":
            lines = lines[1:]
        blocks.append((title, lines))
    return blocks

def color_diff_symbol_line(line):
    # Color lines based on our new markers
    if not sys.stdout.isatty():
        return line
    if line.startswith(ACTUAL_MARK):
        return f"\033[91m{line}\033[0m"  # Red for actual/failing
    if line.startswith(EXPECTED_MARK):
        return f"\033[92m{line}\033[0m"  # Green for expected/passing
    if line.startswith('@@'):
        return f"\033[93;1m{line}\033[0m"
    return line

def normalize_output(text):
    # Strip trailing whitespace from each line, remove trailing blank lines
    lines = [line.rstrip() for line in text.splitlines()]
    # Remove trailing blank lines
    while lines and lines[-1] == "":
        lines.pop()
    # Ensure exactly one trailing newline (POSIX style)
    return "\n".join(lines) + "\n"

def normalize_block_lines(lines):
    # Remove trailing whitespace from each line and strip trailing blank lines
    lines = [line.rstrip() for line in lines]
    while lines and lines[-1] == "":
        lines.pop()
    return lines

COMBINED_MODULES = (
    "vars",
    "lists-indexing",
    "math",
    "lists-mapping",
    "text",
    "functions",
    "pipeline",
    "copy-and-reference",
    "blueprints",
    "destructuring",
    "conditional-flow",
    "complex-computed-index",
    "loops",
    "list-interpolation",
    "conditional-shadowing",
    "conditional-assignment",
    "anon-function-refs",
    "IIFE",
    "recursion",
    "method-references",
    "block-comment",
    "misc",
)
STANDALONE_MODULES = ("classic-algos", "classic-algos-new", "semicolons", "fatal")
POST_PYTHON_BASELINE_MODULES = ("named-arguments", "typed-parameters", "empty-and-typeless")


def module_paths(module, baseline):
    golden_name = f"{module}.golden.enzo"
    golden = TEST_DIR / "golden-files" / golden_name
    baseline_golden = BASELINE_GOLDEN_DIR / golden_name
    if baseline and baseline_golden.is_file():
        golden = baseline_golden
    return (
        TEST_DIR / "test-modules" / f"{module}.enzo",
        golden,
    )


def combine_files(paths):
    return "\n\n".join(normalize_output(path.read_text()).rstrip() for path in paths) + "\n"


def compare_output(test_file, expected, label, command):
    proc = subprocess.run(
        [*command, str(test_file)],
        cwd=SCRIPT_DIR,
        capture_output=True,
        text=True,
    )
    if proc.returncode:
        print(color_error(f"❌ {label}: Enzo exited with status {proc.returncode}."))
        if proc.stderr:
            print(proc.stderr.rstrip(), file=sys.stderr)
        return False

    actual_blocks = split_blocks(normalize_output(proc.stdout))
    expected_blocks = split_blocks(normalize_output(expected))
    failures = []
    for expected_block, actual_block in zip_longest(expected_blocks, actual_blocks):
        expected_lines = display_block(expected_block)
        actual_lines = display_block(actual_block)
        if expected_lines != actual_lines:
            failures.append((expected_lines, actual_lines))

    if not failures:
        print(color_info(f"✅ {label} matches golden file."))
        return True

    print(color_error(f"❌ {label} does NOT match golden file."))
    print(color_expected_header("✔ correct expected outcome"))
    print(color_actual_header("✖ failing actual outcome"))
    if len(actual_blocks) != len(expected_blocks):
        print(f"Expected {len(expected_blocks)} blocks, got {len(actual_blocks)}.")

    for expected_lines, actual_lines in failures:
        print()
        diff = difflib.unified_diff(expected_lines, actual_lines, lineterm="")
        for line in list(diff)[2:]:
            if line.startswith("+"):
                print(color_diff_symbol_line(ACTUAL_MARK + line[1:]))
            elif line.startswith("-"):
                print(color_diff_symbol_line(EXPECTED_MARK + line[1:]))
            else:
                print(color_diff_symbol_line(line))
    print(f"Failing test blocks: {len(failures)} / {max(len(expected_blocks), len(actual_blocks))}")
    return False


def display_block(block):
    if block is None:
        return []
    title, lines = block
    lines = normalize_block_lines(lines)
    if title is not None:
        return [f"//= {title}", *lines]
    return lines


def run_module(module, command, baseline):
    test_file, golden_file = module_paths(module, baseline)
    if not test_file.is_file():
        raise FileNotFoundError(f"Test file not found: {test_file}")
    return compare_output(test_file, golden_file.read_text(), f"tests/test-modules/{test_file.name}", command)


def run_combined_suite(command, baseline):
    test_files, golden_files = zip(*(module_paths(module, baseline) for module in COMBINED_MODULES))
    source = combine_files(test_files)
    expected = combine_files(golden_files)
    # Keep relative includes based in tests/ and leave the checked-in fixtures intact.
    combined = NamedTemporaryFile(mode="w", suffix=".enzo", dir=TEST_DIR, delete=False)
    try:
        with combined:
            combined.write(source)
        return compare_output(combined.name, expected, "tests/combined-tests.enzo", command)
    finally:
        Path(combined.name).unlink()


def main():
    parser = argparse.ArgumentParser(description="Compare an Enzo executable against the shared golden suite.")
    parser.add_argument("--interpreter", type=Path, help="path to an Enzo executable for the current language suite")
    parser.add_argument("module", nargs="?", help="run one standalone fixture")
    parser.add_argument("--all-standalone", action="store_true", help="run all standalone goldens for the selected suite")
    args = parser.parse_args()
    if args.module and args.all_standalone:
        parser.error("choose one module or --all-standalone")
    baseline = args.interpreter is None
    command = ["poetry", "run", "enzo"] if baseline else [str(args.interpreter.resolve())]

    try:
        if args.module:
            return 0 if run_module(args.module, command, baseline) else 1
        if baseline:
            print(color_info(f"Python baseline predates: {', '.join(POST_PYTHON_BASELINE_MODULES)}."))
        if args.all_standalone:
            modules = sorted(
                path.name.removesuffix(".golden.enzo")
                for path in (TEST_DIR / "golden-files").glob("*.golden.enzo")
            )
            if baseline:
                modules = [module for module in modules if module not in POST_PYTHON_BASELINE_MODULES]
            results = [run_module(module, command, baseline) for module in modules]
            return 0 if results and all(results) else 1

        combined_passed = run_combined_suite(command, baseline)
        # Keep the overlapping bubble sort names and the diagnostic fixtures in separate processes.
        modules = STANDALONE_MODULES
        if not baseline:
            modules += POST_PYTHON_BASELINE_MODULES
        standalone_passed = [run_module(module, command, baseline) for module in modules]
        return 0 if combined_passed and all(standalone_passed) else 1
    except OSError as exc:
        print(color_error(f"❗ {exc}"), file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
