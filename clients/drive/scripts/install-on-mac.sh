#!/bin/bash
# Build OwnWing Drive, sign it and put it in /Applications, from a Terminal window on the Mac (signing
# needs the unlocked login keychain, which an SSH session doesn't have). tools/scripts/agent/mac.sh
# drive install opens this in Terminal and follows its log, clients/drive/mac/.build/install.log.
set -euo pipefail
export PATH=/opt/homebrew/bin:/usr/local/bin:$PATH
unset SDKROOT LIBRARY_PATH LDFLAGS CPATH CFLAGS CPPFLAGS CC CXX
cd "$(dirname "$0")"
mkdir -p ../mac/.build
exec > >(tee ../mac/.build/install.log) 2>&1
./mac.sh install && echo "· done" || echo "· failed"
