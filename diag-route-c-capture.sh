#!/bin/sh
# DIAG-ROUTE-C: Capture frame-timing data during SplitPane drag.
set -e
cd "$(dirname "$0")"
export HAL_PROFILE_RESIZE=1
export HAL_PROFILE_RESIZE_PERFRAME=1
export HAL_PROFILE_ROUTE_C=1
cargo run --release --example showcase 2>&1 | tee diag-route-c-raw.log
grep -E '^\[HAL_PROFILE_RESIZE\]|^\[HAL_PROFILE_RESIZE_PERFRAME\]|^\[ROUTE_C\]' diag-route-c-raw.log > diag-route-c-filtered.log
