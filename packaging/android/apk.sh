#!/bin/zsh
# The signed release APK: builds the Rust library (PROFILE=dist, fat LTO, stripped; ABIS default
# arm64-v8a), then Gradle's release APK signed with the key the base app shipped under (the keychain
# items keep their old labels: it is the same key, and installed copies only update under it), then
# checks the signature and the 16 KB alignment. Writes
# dist/android-<version>/atonacht-<version>-android-arm64.apk and its .sha256
# (scripts/publish-downloads.sh takes it as it is).
#
# The key is never in the repository: the keystore (PKCS12, alias "atonacht") is in the login keychain
# as `atonacht-android-keystore` (base64) and its password as `atonacht-android-keystore-password`; it
# is written to a temporary file for the build and removed after. Lose it and installed copies can't
# be updated (Android only takes an update signed with the same key), so a copy is kept offline.
set -e
cd "${0:A:h}/../.."
source packaging/android/env.sh
abis=(${=ABIS:-arm64-v8a})
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[[ -n $SKIP_RUST ]] || ABIS="$abis" PROFILE=dist packaging/android/build-rust.sh

tmp=$(mktemp -d); trap 'rm -rf $tmp' EXIT
security find-generic-password -s atonacht-android-keystore -w | base64 -d > $tmp/atonacht.p12
export ATONACHT_ANDROID_KEYSTORE=$tmp/atonacht.p12 ATONACHT_ANDROID_KEY_ALIAS=atonacht
export ATONACHT_ANDROID_KEYSTORE_PASSWORD="$(security find-generic-password -s atonacht-android-keystore-password -w)"
(cd packaging/android && ./gradlew -q --no-daemon assembleRelease)

bt=$(ls -d $ANDROID_HOME/build-tools/* | sort -V | tail -1)
apk=packaging/android/app/build/outputs/apk/release/app-release.apk
$bt/zipalign -c -P 16 -v 4 $apk > /dev/null
$bt/apksigner verify --print-certs $apk | grep -E 'Signer #1 certificate (DN|SHA-256)'
out=dist/android-$version
mkdir -p $out
name=atonacht-$version-android-${abis[1]/arm64-v8a/arm64}.apk
(( ${#abis} > 1 )) && name=atonacht-$version-android.apk
cp $apk $out/$name
(cd $out && shasum -a 256 $name > $name.sha256)
ls -l $out/$name
