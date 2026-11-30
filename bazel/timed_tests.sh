#!/usr/bin/env bash
# Runs a crate's unit-test binary, given first, on the tests the rest of the arguments name:
# its timed tests, which zirc_rust_library's unit tests skip so they run here alone, as an
# exclusive test, with nothing beside them (rust.bzl, timed_tests).
set -euo pipefail
binary=$1
shift
exec "$binary" "$@"
