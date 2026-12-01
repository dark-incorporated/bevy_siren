#!/usr/bin/env bash
# Fetch the ONNX Runtime static library `ort-sys` links, into the directory named, and print that directory.
#
#   tools/fetch_onnxruntime.sh .onnxruntime     # writes .onnxruntime/libonnxruntime.a
#
# **Why this exists, and why the crate does not do it itself.** `ort`'s `download-binaries` feature fetches this same
# archive on the build script's first run and extracts it under `$XDG_CACHE_HOME/ort.pyke.io` — `~/.cache/ort.pyke.io`
# on Linux. A self-hosted GitHub Actions runner keeps `CARGO_TARGET_DIR` between jobs but runs each job in a fresh
# container, so the build script's fingerprint survives while the directory it extracted into does not: the next job
# replays the cached `cargo:rustc-link-search=native=/home/runner/.cache/ort.pyke.io/dfbin/…` and the link dies with
# `error: could not find native static library `onnxruntime`` (bevy_siren#51). Fetching here and pointing
# `ORT_LIB_LOCATION` at the result keeps the decision out of a cache the job cannot see.
#
# The URL and the hash are the `x86_64-unknown-linux-gnu`, no-extra-features row of `build/download/dist.tsv` in
# `ort-sys 2.0.0-rc.15` — the version `Cargo.toml` pins as `ort = "=2.0.0-rc.15"`. **A change to that pin is a change
# to this file**: a binding and a library of different versions either refuse each other or silently misbehave.
set -euo pipefail

dir="${1:?usage: fetch_onnxruntime.sh <dir>}"
url="https://cdn.pyke.io/0/pyke:ort-rs/ms@1.31.0/x86_64-unknown-linux-gnu.tar.lzma2"
sha="02aac0d3b4927026292088986d7a377c657c88761b1c068be217a67b35447678"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

curl -fsSL --retry 3 --retry-delay 2 -o "$tmp/ort.tar.lzma2" "$url"
# Quiet, because the only thing this script prints on success is the directory: a caller that does
# `lib=$(fetch_onnxruntime.sh …)` must not capture `ort.tar.lzma2: OK` into the path it exports.
echo "$sha  $tmp/ort.tar.lzma2" | sha256sum -c --strict --quiet -
# The archive is a **raw LZMA2 stream**, not an `.xz` container — `ort-sys` decodes it with
# `lzma_rust2::Lzma2Reader::new(reader, 1 << 26, None)` — so `xz` has to be told the format and the 64 MiB dictionary.
xz --format=raw --lzma2=dict=64MiB -dc "$tmp/ort.tar.lzma2" | tar -x -C "$tmp" libonnxruntime.a

mkdir -p "$dir"
mv "$tmp/libonnxruntime.a" "$dir/libonnxruntime.a"
# **Absolute, because the caller exports it and a later step runs from a different cwd.** `ort-sys` joins this path
# with `libonnxruntime.a`, so a relative one would name a file the linker looks for beside itself, not in the workspace.
cd "$dir" && pwd
