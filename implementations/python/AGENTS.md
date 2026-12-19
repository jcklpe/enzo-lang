# Python interpreter development
The shared fixtures and golden files live in [`tests/`](../../tests/). Follow the [approval rule](../../AGENTS.md#tests-and-golden-files) when working with them.

## Run and debug
- Run Python interpreter commands from `implementations/python/`. Use `poetry run python` for scripts and `poetry run enzo` for the CLI.
- Keep debugging scripts in `debugging/`. Check existing scripts and module exports before creating a reproducer or adding imports.
- Use `poetry run python run_tests.py` for golden comparisons. In the diff, ✔ marks the expected line and ✖ marks the failing actual line.

## Parser and evaluator
- Import `Tokenizer` from `src.enzo_parser.tokenizer` and `parse` from `src.enzo_parser.parser`. Use the existing parser to produce the AST. Node definitions are in `src.enzo_parser.ast_nodes`.
- Import `eval_ast`, `_env`, and `_initialize_builtin_variants` from `src.evaluator`. If a reproducer calls `_env.clear()`, immediately call `_initialize_builtin_variants()` to restore the built-in variants.
- Centralize error messages in `src/error_messaging.py` and error classes in `src/error_handling.py`.
- `True` and `False` are built-in Blueprint variants. Blueprints describe product types and Blueprint variant groups describe sum types. Enzo has no dedicated Boolean type.
