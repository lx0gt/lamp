#!/bin/sh
# Builds the light engine (crates/lamp-light) for the phone and for the simulator: `engine.sh [phone|sim] [rust target]`.
set -e
cd "$(dirname "$0")/.."
export IPHONEOS_DEPLOYMENT_TARGET=26.0
for t in aarch64-apple-ios:phone "${2:-aarch64-apple-ios-sim}:sim"; do
  [ -z "$1" ] || [ "$1" = "${t##*:}" ] || continue
  rustup target add "${t%%:*}"
  cargo rustc --release -p lamp-light --lib --target "${t%%:*}" --crate-type staticlib
  mkdir -p "phone/engine/${t##*:}"
  cp "target/${t%%:*}/release/liblamp_light.a" "phone/engine/${t##*:}/"
done
