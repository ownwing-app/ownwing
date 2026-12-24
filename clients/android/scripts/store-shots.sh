#!/bin/bash
# The store pictures (F-Droid reads them at each tag): drawn from the app's own screens by StoreShotsTest.
set -euo pipefail
cd "$(dirname "$0")/../../.."
I=clients/android/app/src/test/snapshots/images; O=clients/android/app/fastlane/metadata/android/en-US/images/phoneScreenshots
tools/scripts/agent/android.sh recordPaparazziDebug --tests 'app.ownwing.StoreShotsTest'
for n in 1 2 3 4 5 6; do mv -f "$I"/app.ownwing_StoreShotsTest_*_store_$n.png "$O/$n.png"; done
ls "$O"
