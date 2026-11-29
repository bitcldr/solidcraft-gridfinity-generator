#!/bin/sh
# Runs the scenario tests in tools/scenarios (see tools/scenario.py).
# -u prints each result as it comes, so a CI log shows progress.
exec python3 -u "$(dirname "$0")/scenario.py" "$@"
