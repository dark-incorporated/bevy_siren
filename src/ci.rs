//! **The two things CI has to get right, held where a test can see them.**
//!
//! Both are properties of the `build (standalone) + test` job on the self-hosted runner, and neither can be shown by
//! building this crate: one is a program the runner image must carry, the other is an environment variable a step must
//! export before a later step links. Each has cost the job a red run, and each is one workflow edit from coming back.
//!
//! | Test | What it holds | Issue |
//! |---|---|---|
//! | [`ci::ci_checks_ffprobe_before_the_tests_that_run_it`](ci_checks_ffprobe_before_the_tests_that_run_it) | the job asks for `ffprobe` before `tests/demo.rs` runs it | `#50` |
//! | [`ci::ci_fetches_onnxruntime_into_the_job_before_building_semantic`](ci_fetches_onnxruntime_into_the_job_before_building_semantic) | the job fetches ONNX Runtime into itself before `ort-sys` links | `#51` |
//!
//! The module is compiled only for tests, so none of it reaches a consumer's build.

#![cfg(test)]

/// **The suite shells out to `ffprobe`, and CI once discovered that as a panic instead of a step.**
///
/// `tests/demo.rs`'s `the_video_is_the_tour_and_carries_its_sound` runs `ffprobe` on `docs/media/demo/tour.mp4` to hold
/// the shipped video to H.264, AAC, 720p and about a minute. That is the one place this crate's tests need a program it
/// does not build, and the runner image did not carry it: `Test` died
/// `ffprobe: Os { code: 2, kind: NotFound }` at `tests/demo.rs:321` and every later step of the job — `Test (serde)`
/// through `Test (all features)` — was skipped, so the job had been red since 2026-11-04 while the rest of the suite
/// was green (`bevy_siren#50`).
///
/// The image carries `ffmpeg` now (`home-cloud`'s `Containerfile` installs it, with `ffprobe` beside it). What this
/// test keeps is the **statement**: a step that asks for `ffprobe` before anything runs, so a runner without it fails
/// naming the reason at the top of the job rather than as a panic inside a Bevy test. There is no fallback and no
/// install step here — the image carries the tool or the job says so and stops.
///
/// `tests/demo.rs`'s header records that the sound-set half is the part a `cargo test` can do *without* ffmpeg; the
/// video test is the part that cannot be skipped or weakened, because the video is linked from the README and a
/// re-render that drops its audio is a red test by design.
#[test]
fn ci_checks_ffprobe_before_the_tests_that_run_it() {
    let build_job = job("build");

    let test = build_job.find("- name: Test\n").expect("the `build` job must have a `Test` step");
    // The `Test` step runs the whole `all` binary (`cargo test`), which includes `tests/demo.rs`; there is no
    // per-file step to point at, which is exactly why a missing program surfaces as a panic rather than a skipped
    // step.
    assert!(
        build_job[test..].contains("run: cargo test\n"),
        "the `Test` step must run `cargo test`, the binary `tests/demo.rs` is a module of"
    );

    let check = build_job.find("- name: Check ffprobe").unwrap_or_else(|| {
        panic!(
            "the `build` job must check `ffprobe` before `Test`: the runner image is the only source of it, and \
             without this step a runner that lacks it fails as `ffprobe: Os {{ code: 2, kind: NotFound }}` inside a \
             Bevy test, skipping every later step (#50)"
        )
    });
    assert!(check < test, "`Check ffprobe` must run before `Test`, or it explains nothing");

    let step = &build_job[check..test];
    assert!(
        step.contains("command -v ffprobe"),
        "`Check ffprobe` must ask the shell for `ffprobe` on `PATH`, which is how the test itself finds it"
    );
    assert!(
        step.contains("home-cloud") || step.contains("runner image"),
        "`Check ffprobe` must say in its failure where the tool comes from — the runner image in `home-cloud`, which \
         this repository cannot change"
    );
}

/// **`ort-sys`'s download is a cache the job cannot see.**
///
/// `Cargo.toml` turns on `ort`'s `download-binaries`, so `ort-sys`'s build script fetches a prebuilt ONNX Runtime and
/// extracts it under the user cache directory (`$XDG_CACHE_HOME/ort.pyke.io` on Linux, from `dirs::cache_dir()`, **not**
/// under `CARGO_HOME` or `OUT_DIR`). The self-hosted runner keeps `CARGO_TARGET_DIR` between jobs but gives every job a
/// fresh container, so the build script's fingerprint — and the absolute `rustc-link-search` path recorded inside it —
/// outlives the directory, and the next job replays a path that does not exist (`bevy_siren#51`).
///
/// The fix is a step that fetches the library into the job's own `$RUNNER_TEMP` and names it with `ORT_LIB_LOCATION`,
/// which `ort-sys` reads **before** it would download anything (`build/main.rs`). That ordering — fetch, then build —
/// is the whole of the fix, and a workflow can lose it in one edit: this is the ratchet that keeps it, because the
/// failure it prevents appears a job later, in a cache, far from the commit that dropped it.
#[test]
fn ci_fetches_onnxruntime_into_the_job_before_building_semantic() {
    let build_job = job("build");

    assert!(
        build_job.contains("cargo build --features semantic"),
        "`Build (semantic)` has left the `build` job; this ratchet no longer watches the step it was written for"
    );

    let fetch = build_job.find("- name: Fetch ONNX Runtime").unwrap_or_else(|| {
        panic!(
            "the build job must have a `Fetch ONNX Runtime` step: `ort-sys` caches the path it extracted into, and the \
             next job cannot use it (#51)"
        )
    });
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

/// The archive the fetch script unpacks is a **raw LZMA2 stream**, not an `.xz` container.
///
/// `ort-sys` decodes it with `lzma_rust2::Lzma2Reader::new(reader, 1 << 26, None)`, so a script that runs `tar -xJf`
/// or `xz -d` on it fails. Asserted here because that failure is a red CI job in the middle of a build, and the two
/// flags are one edit away from being dropped.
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
fn job(key: &str) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows/ci.yml");
    let workflow = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("`{path}`: {e}"));
    let head = format!("\n  {key}:");
    let start = workflow.find(&head).unwrap_or_else(|| panic!("`{key}:` is not a job in ci.yml"));
    let body = &workflow[start + head.len()..];
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        if !line.trim().is_empty() && line.len() - line.trim_start_matches(' ').len() <= 2 {
            return body[..offset].to_owned();
        }
        offset += line.len();
    }
    body.to_owned()
}
