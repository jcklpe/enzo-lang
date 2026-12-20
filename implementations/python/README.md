# Archived Python interpreter
The Python interpreter represents Enzo at `e95d72b`. Its test runner loads the fixtures and goldens from that commit. Current language development continues in the [Rust implementation](../rust/README.md).

From the repository root of a Git checkout containing `e95d72b`, install the Poetry environment and run the archived suite.

```sh
cd implementations/python
poetry install
poetry run python run_tests.py
```

Pass a module name for a single comparison, for example `poetry run python run_tests.py conditional-assignment`. The [demo notebook](demo.ipynb) also runs [in Colab](https://colab.research.google.com/github/jcklpe/enzo-lang/blob/master/implementations/python/demo.ipynb). The [debugging scripts](debugging/) document earlier experiments and may refer to paths from those checkouts.
