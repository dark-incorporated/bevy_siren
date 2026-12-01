# #51: the runner slot's own `ort-sys` build output

`runner-slot-ort-sys-output.txt` is `target/debug/build/ort-sys-*/output` from the CI slot's cache on big
(`~/gh-runners/cache/dark-incorporated__bevy_siren/s1/`), copied verbatim. It is the state the second job of that
slot replays:

```
cargo:rustc-link-search=native=/home/runner/.cache/ort.pyke.io/dfbin/x86_64-unknown-linux-gnu/02aac0d3…
cargo:rustc-link-lib=static=onnxruntime
```

`/home/runner` is the container's home, and every job of a slot runs in a fresh container, so `/home/runner/.cache` is
empty when that `-L` is replayed. `ort-sys` itself did not re-run — Cargo kept this script's output because nothing it
fingered changed — so the `-L` outlives the directory, and the link fails with `could not find native static library
`onnxruntime`` rather than at download time. `ORT_LIB_LOCATION` is `rerun-if-env-changed` in `ort-sys`'s own
`build/vars.rs::get`, so setting it re-runs the script and replaces this line; clearing it reverts the line, measured on
this Mac in a warm target:

```
$ ORT_LIB_LOCATION=/tmp/fleet/fakedir cargo build     # 1.78 s, ort recompiled
cargo:rustc-link-search=native=/tmp/fleet/fakedir
$ cargo build                                          # 1.83 s
cargo:rustc-link-search=native=/Users/ladvien/Library/Caches/ort.pyke.io/dfbin/aarch64-apple-darwin/4033efca…
```
