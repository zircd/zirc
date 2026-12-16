#!/usr/bin/env bash
# Brings played.json up to date with what the web client draws now: runs //oss/web:played_test,
# which leaves what it drew in its outputs, and copies that in. Run
#
#   bazel run //fixtures/home:played
#
# then look at zirc.dev's home page's hero, and commit it with whatever changed what the client draws.
set -euo pipefail
cd "${BUILD_WORKSPACE_DIRECTORY:?run with bazel run //fixtures/home:played}"
# One local build at a time, light: the Mac runs CI's jobs too.
bazel test //oss/web:played_test --jobs=4 --test_output=errors || true
made=$(find -L "$(bazel info bazel-testlogs)/oss/web/played_test/test.outputs" -name played.json | head -1)
[ -n "$made" ] || { echo "played_test drew nothing: see its log" >&2; exit 1; }
if cmp -s "$made" fixtures/home/played.json; then
    echo "played.json is up to date"
else
    cat "$made" > fixtures/home/played.json
    echo "fixtures/home/played.json"
fi
