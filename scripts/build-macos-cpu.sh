#!/bin/bash
# Compatibility entry point for the dev.4 local build command.
exec "$(dirname "$0")/build-macos-mining.sh" "$@"
