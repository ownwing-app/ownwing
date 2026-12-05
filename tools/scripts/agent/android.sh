#!/bin/bash
# The Android app's Gradle in Docker (JDK 17 + the Android SDK, clients/android/dev/Dockerfile), from any folder.
#   tools/scripts/agent/android.sh test                    # the JVM unit tests (contract fixtures, sign-in, rules)
#   tools/scripts/agent/android.sh assembleDebug           # the APK: clients/android/app/build/outputs/apk/debug/
#   tools/scripts/agent/android.sh check                   # tests + lint, what the `android` check area runs
# Any Gradle task or flag works; the Gradle home (wrapper, dependencies) is cached across runs.
set -eu
. "$(dirname "$0")/lib.sh"
tag="ownwing-android-dev:$(sha256sum "$REPO/clients/android/dev/Dockerfile" | cut -c1-12)"
if ! docker image inspect "$tag" >/dev/null 2>&1; then
  echo "== building $tag (once)"
  docker build -q -t "$tag" "$REPO/clients/android/dev" >/dev/null
fi
mkdir -p "$CACHE/gradle-home"
exec docker run --rm -v "$REPO":/repo -v "$CACHE/gradle-home":/gradle -e GRADLE_USER_HOME=/gradle \
  -e HOME=/tmp -w /repo/clients/android -u "$(id -u):$(id -g)" "$tag" ./gradlew --no-daemon --console=plain "$@"
