#!/bin/sh
# Runs the scenario tests in tools/testing/scenarios (see tools/testing/scenario.py).
# -u prints each result as it comes, so a CI log shows progress.
exec python3 -u "$(dirname "$0")/scenario.py" "$@"
