//! **The semantic feature must build in CI, and the thing that stopped it was a cache the job cannot see.**
//!
//! `Cargo.toml` turns on `ort`'s `download-binaries`, so `ort-sys`'s build script fetches a prebuilt ONNX Runtime and
//! extracts it under the user cache directory (`$XDG_CACHE_HOME/ort.pyke.io` on Linux, from `dirs::cache_dir()`, **not**
//! under `CARGO_HOME` or `OUT_DIR`). The self-hosted runner keeps `CARGO_TARGET_DIR` between jobs but
//! gives every job a fresh container, so the build script's fingerprint — and the absolute `rustc-link-search` path
//! recorded inside it — outlives the directory, and the next job links nothing (`bevy_siren#51`).
//!
//! The fix is a step that fetches the library into the job's own workspace and names it with `ORT_LIB_LOCATION`, which
//! `ort-sys` reads **before** it would download anything (`build/main.rs`). That ordering — fetch, then build — is the
//! whole of the fix, and a workflow can lose it in one edit: this module is the ratchet that keeps it, because the
//! failure it prevents appears a job later, in a cache, far from the commit that dropped it.

#![cfg(all(test, feature = "semantic"))]

/// The step that fetches the library, and the step that needs it, in that order.
///
/// Asserted on the workflow rather than on a build, because what went wrong is a property of the *job* — the second
/// job of a slot replays the first job's cached build script — and no test in this crate can run two CI jobs.
#[test]
fn ci_fetches_onnxruntime_into_the_job_before_building_semantic() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows/ci.yml");
    let workflow = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("`{path}`: {e}"));

    let build_job = job(&workflow, "build");
    assert!(
        build_job.contains("cargo build --features semantic"),
        "`Build (semantic)` has left the `build` job; this ratchet no longer watches the step it was written for"
    );

    let fetch = build_job
        .find("- name: Fetch ONNX Runtime")
        .unwrap_or_else(|| panic!("the build job must have a `Fetch ONNX Runtime` step: `ort-sys` caches the path it extracted into, and the next job cannot use it (#51)"));
    let build = build_job.find("- name: Build (semantic)").expect("the `Build (semantic)` step");
    assert!(
        fetch < build,
        "`Fetch ONNX Runtime` must run before `Build (semantic)`, or the build never sees `ORT_LIB_LOCATION`"
    );

    let step = &build_job[fetch..build];
    assert!(
        step.contains("tools/fetch_onnxruntime.sh"),
        "the fetch step must run `tools/fetch_onnxruntime.sh`, which is the one place the archive's URL and hash live"
    );
    assert!(
        step.contains("ORT_LIB_LOCATION=") && step.contains("GITHUB_ENV"),
        "the fetch step must export `ORT_LIB_LOCATION` through `$GITHUB_ENV`, which is what makes `ort-sys` take the \
         user-provided branch instead of its own download"
    );
}

/// The archive the script fetches is a **raw LZMA2 stream**, not an `.xz` container.
///
/// `ort-sys` decodes it with `lzma_rust2::Lzma2Reader::new(reader, 1 << 26, None)`, so a script that runs `tar -xJf`
/// or `xz -d` on it fails. Asserted here because the failure would be a red CI job in the middle of a build, and the
/// two flags are one edit away from being dropped.
#[test]
fn the_fetch_script_decodes_the_archives_raw_lzma2_stream() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/fetch_onnxruntime.sh");
    let script = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("`{path}`: {e}"));
    assert!(
        script.contains("--format=raw") && script.contains("--lzma2=dict=64MiB"),
        "`tools/fetch_onnxruntime.sh` must decode the archive with `xz --format=raw --lzma2=dict=64MiB`, the stream \
         `ort-sys`'s own `lzma_rust2::Lzma2Reader::new(reader, 1 << 26, None)` reads"
    );
    assert!(
        script.contains("sha256sum -c"),
        "`tools/fetch_onnxruntime.sh` must check the archive against the hash it pins before a byte of it is used"
    );
    // **The one thing this script prints is the directory a caller exports**, and `ort-sys` joins it with a filename,
    // so a relative path prints fine here and links nothing in the job that sets it.
    assert!(
        script.contains("pwd"),
        "`tools/fetch_onnxruntime.sh` must print an absolute directory (it is exported as `ORT_LIB_LOCATION`, which \
         `ort-sys` joins with `libonnxruntime.a`)"
    );
}

/// One job of the workflow by its key under `jobs:`, body only.
///
/// A job is a line `  <key>:` at two spaces of indentation, and its body is every following line that is blank or
/// indented deeper — where the steps are. A line-wise walk is what makes that right: slicing on `"\n  "` would end the
/// body at the first step, whose own six-space indent starts with the same two characters.
fn job<'a>(workflow: &'a str, key: &str) -> &'a str {
    let head = format!("\n  {key}:");
    let start = workflow.find(&head).unwrap_or_else(|| panic!("`{key}:` is not a job in ci.yml"));
    let body = &workflow[start + head.len()..];
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        if !line.trim().is_empty() && line.len() - line.trim_start_matches(' ').len() <= 2 {
            return &body[..offset];
        }
        offset += line.len();
    }
    body
}
