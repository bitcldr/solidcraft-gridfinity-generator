#!/bin/sh
# Runs the scenario tests in tools/scenarios (see tools/scenario.py).
exec python3 "$(dirname "$0")/scenario.py" "$@"
