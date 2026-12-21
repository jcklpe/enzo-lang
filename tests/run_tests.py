#!/usr/bin/env python3
import argparse
import difflib
import os
import re
import subprocess
import sys
from itertools import zip_longest
from pathlib import Path
from tempfile import NamedTemporaryFile, TemporaryDirectory

# Use these for diff output instead of '+' and '-'
EXPECTED_MARK = '✔'
ACTUAL_MARK = '✖'

TEST_DIR = Path(__file__).resolve().parent
RUST_EXECUTABLE = TEST_DIR.parent / "implementations" / "rust" / "target" / "release" / "enzo"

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

def highlight(line, color):
    if sys.stdout.isatty() and "NO_COLOR" not in os.environ:
        return f"\033[{color}m{line}\033[0m"
    return line


def color_diff_symbol_line(line):
    if line.startswith(ACTUAL_MARK):
        return highlight(line, "91")
    if line.startswith(EXPECTED_MARK):
        return highlight(line, "92")
    if line.startswith("@@"):
        return highlight(line, "93;1")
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

BASELINE_COMBINED_MODULES = (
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
CURRENT_COMBINED_MODULES = BASELINE_COMBINED_MODULES
BASELINE_STANDALONE_MODULES = ("classic-algos", "classic-algos-new", "semicolons", "fatal")
CURRENT_STANDALONE_MODULES = BASELINE_STANDALONE_MODULES + (
    "named-arguments",
    "typed-parameters",
    "empty-and-typeless",
)


def module_paths(test_dir, module):
    return (
        test_dir / "test-modules" / f"{module}.enzo",
        test_dir / "golden-files" / f"{module}.golden.enzo",
    )


def combine_files(paths):
    return "\n\n".join(normalize_output(path.read_text()).rstrip() for path in paths) + "\n"


def compare_output(test_file, expected, label, command, cwd):
    proc = subprocess.run(
        [*command, str(test_file)],
        cwd=cwd,
        capture_output=True,
        text=True,
    )
    if proc.returncode:
        print(highlight(f"❌ {label}: Enzo exited with status {proc.returncode}.", "31"))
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
        print(highlight(f"✅ {label} matches golden file.", "94"))
        return True

    print(highlight(f"❌ {label} does NOT match golden file.", "31"))
    print(highlight("✔ correct expected outcome", "32"))
    print(highlight("✖ failing actual outcome", "31"))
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


def run_module(test_dir, module, command, cwd):
    test_file, golden_file = module_paths(test_dir, module)
    if not test_file.is_file():
        raise FileNotFoundError(f"No fixture named '{module}' in the selected suite")
    return compare_output(
        test_file, golden_file.read_text(), f"tests/test-modules/{test_file.name}", command, cwd
    )


def run_combined_suite(test_dir, command, modules, cwd):
    test_files, golden_files = zip(*(module_paths(test_dir, module) for module in modules))
    source = combine_files(test_files)
    expected = combine_files(golden_files)
    # Keep relative includes based in the selected fixture tree.
    combined = NamedTemporaryFile(mode="w", suffix=".enzo", dir=test_dir, delete=False)
    try:
        with combined:
            combined.write(source)
        return compare_output(combined.name, expected, "tests/combined-tests.enzo", command, cwd)
    finally:
        Path(combined.name).unlink()


def run_suite(test_dir, command, args, combined, standalone, cwd):
    try:
        if args.module:
            return 0 if run_module(test_dir, args.module, command, cwd) else 1
        if args.all_standalone:
            modules = sorted(
                path.name.removesuffix(".golden.enzo")
                for path in (test_dir / "golden-files").glob("*.golden.enzo")
            )
            results = [run_module(test_dir, module, command, cwd) for module in modules]
            return 0 if results and all(results) else 1

        combined_passed = run_combined_suite(test_dir, command, combined, cwd)
        # Keep the overlapping bubble sort names and the diagnostic fixtures in separate processes.
        standalone_passed = [run_module(test_dir, module, command, cwd) for module in standalone]
        return 0 if combined_passed and all(standalone_passed) else 1
    except OSError as exc:
        print(highlight(f"❗ {exc}", "31"), file=sys.stderr)
        return 1


def check_cli(label, command, cwd, *, stdout, stderr="", status=0, source=None):
    try:
        result = subprocess.run(
            command, cwd=cwd, input=source, capture_output=True, text=True, timeout=10,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        print(highlight(f"❌ {label}: {exc}", "31"))
        return False

    actual = result.returncode, result.stdout, result.stderr
    expected = status, stdout, stderr
    if actual == expected:
        print(highlight(f"✅ {label}", "94"))
        return True

    print(highlight(f"❌ {label}", "31"))
    for field, want, got in zip(("exit status", "stdout", "stderr"), expected, actual):
        if want != got:
            print(f"  {field}: expected {want!r}, got {got!r}")
    return False


def run_cli_checks(executable, transcript_command, cwd):
    repl_passed = check_cli(
        "REPL keeps a session and recovers after a syntax error",
        [str(executable)],
        cwd,
        source=""")
$x: 4;
f: (
    param $n: ;
    return($x + $n);
);
f(2);
[9, 7] then $this.2;
""",
        stdout="error: unmatched parenthesis\n\t)\n6\n7\n",
    )
    with TemporaryDirectory(prefix="enzo-cli-") as directory:
        root = Path(directory)
        (root / "nested").mkdir()
        includes = root / "includes.enzo"
        includes.write_text(
            "@include nested/library.enzo\n@include nested/library.enzo\n"
            "@include absent.enzo\n$number;\n"
        )
        (root / "nested/library.enzo").write_text(
            "@include ../includes.enzo\n/'\n@include commented-out.enzo\n'/\n$number: 42;\n"
        )
        includes_passed = check_cli(
            "Transcript resolves relative includes, skips repeats, and recovers",
            [*transcript_command, str(includes)],
            cwd,
            stdout="error: included file not found: absent.enzo\n\t@include absent.enzo\n42\n",
        )

        failing = root / "failing.enzo"
        failing.write_text('"before";\nmissing-function();\n"after";\n')
        script_passed = check_cli(
            "File execution reports its first error on stderr and exits unsuccessfully",
            [str(executable), str(failing)],
            cwd,
            stdout='"before"\n',
            stderr="error: undefined variable\n\tmissing-function();\n",
            status=1,
        )
    return repl_passed and includes_passed and script_passed


def parse_arguments(description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--interpreter", type=Path, help="path to an executable for the current language suite")
    parser.add_argument(
        "--interpreter-arg",
        action="append",
        default=[],
        help="argument to pass to a custom interpreter before the fixture path",
    )
    parser.add_argument("module", nargs="?", help="run one standalone fixture")
    parser.add_argument("--all-standalone", action="store_true", help="run all standalone goldens in separate processes")
    args = parser.parse_args()
    if args.module and args.all_standalone:
        parser.error("choose one module or --all-standalone")
    if args.interpreter_arg and not args.interpreter:
        parser.error("--interpreter-arg requires --interpreter")
    return args


def run_current(args):
    executable = (args.interpreter or RUST_EXECUTABLE).resolve()
    transcript_args = args.interpreter_arg if args.interpreter else ["--transcript"]
    command = [str(executable), *transcript_args]
    suite_status = run_suite(
        TEST_DIR,
        command,
        args,
        CURRENT_COMBINED_MODULES,
        CURRENT_STANDALONE_MODULES,
        TEST_DIR.parent,
    )
    if args.module or args.all_standalone:
        return suite_status
    cli_passed = run_cli_checks(executable, command, TEST_DIR.parent)
    return 0 if suite_status == 0 and cli_passed else 1


if __name__ == "__main__":
    sys.exit(run_current(parse_arguments("Check the current Enzo implementation against the shared goldens and CLI contract.")))
