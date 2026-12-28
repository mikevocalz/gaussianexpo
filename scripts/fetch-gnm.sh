#!/usr/bin/env bash
# Downloads GNM Body v4 (Apache-2.0, https://github.com/google/GNM) and builds the example's assets.
#
# Set DEMO_SPLATS to change the size of the mannequin's cloud from 200,000 splats.
set -euo pipefail
cd "$(dirname "$0")/.."

url=https://huggingface.co/google/gnm-v4/resolve/main/v4_0/gnm_body.npz
sha256=262c7a3ff1a3b28926b3b251324a58c465eace7a8d1950c9da28f41db3556353
model=.cache/gnm_body.npz

verify() { echo "$sha256  $model" | shasum -a 256 -c - >/dev/null 2>&1; }

mkdir -p .cache example/assets
# Offline CI branches must use the existing verified model cache.
if [[ "${GITHUB_HEAD_REF:-}" == offline/* ]] && ! verify; then
  echo "Offline build requires a verified $model cache" >&2
  exit 1
fi
verify || curl --fail --location --silent --show-error --output "$model" "$url"
verify || { echo "$model does not match its checksum" >&2 && exit 1; }

run=(cargo run --locked --release --quiet -p gaussian-gnm --features npz --bin)
"${run[@]}" gnm-pack -- "$model" example/assets/persona.gnmpack --bake-identity average
"${run[@]}" gnm-demo-cloud -- "$model" example/assets/mannequin.splat "${DEMO_SPLATS:-200000}"
