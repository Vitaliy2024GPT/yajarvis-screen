#!/bin/bash
# Программа для планшета: без Gradle и библиотек, 10 с. Итог — dist/jarvis-screen.apk. Подпись — ваш отладочный ключ Android.
set -euo pipefail
cd "$(dirname "$0")"; S="${ANDROID_HOME:?укажите папку Android SDK}"; B=$S/build-tools/35.0.0; J=$S/platforms/android-35/android.jar; W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
mkdir -p ../dist "$W/c" "$W/d"
$B/aapt2 compile --dir res -o "$W/res.zip"
$B/aapt2 link -o "$W/a.apk" -I "$J" --manifest AndroidManifest.xml "$W/res.zip"
javac -Xlint:all,-options -source 17 -target 17 -classpath "$J" -d "$W/c" $(find src -name '*.java')
$B/d8 --release --min-api 30 --lib "$J" --output "$W/d" $(find "$W/c" -name '*.class')
(cd "$W/d" && zip -q "$W/a.apk" classes.dex)
$B/zipalign -f 4 "$W/a.apk" "$W/b.apk"
$B/apksigner sign --ks ~/.android/debug.keystore --ks-pass pass:android --out ../dist/jarvis-screen.apk "$W/b.apk"
$B/apksigner verify ../dist/jarvis-screen.apk; $B/aapt2 dump badging ../dist/jarvis-screen.apk | grep -E "^package|launchable|uses-perm|sdkV|targetS"; ls -la ../dist/jarvis-screen.apk; sha256sum ../dist/jarvis-screen.apk
