#!/bin/bash
# The data dependency builds the Foundation-importing ObjC library for the
# target platform; the test passes when that build succeeded.
set -euo pipefail
echo "Foundation ObjC library compiled for the target platform"
