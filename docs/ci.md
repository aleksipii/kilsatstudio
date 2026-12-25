# CI guide

Status: workflow statements checked against `.github/workflows/*.yml` on `main` at `054f92d`; no workflow run was executed for this update. Date: 2026-12-26

This describes the CI as defined by the files in `.github/workflows/` on
`main` at the time of writing. Statements were checked against those files;
anything not verifiable from the repository is marked **(unverified)**.

## Workflows

The repository is public. `Ubuntu` means `ubuntu-latest`; `macOS` means
`macos-15` unless noted. "PR" is a `pull_request` event. Unless noted, the
workflows below use a `concurrency` group keyed on the PR number (or ref for
pushes); `cancel-in-progress` is on for PRs (see "Concurrency" below).

| Workflow (file) | Triggers | Runner | What it verifies |
| --- | --- | --- | --- |
| Audio foundation (`audio.yml`) | PR and push to `main` / `kilsatstudio1.0`; path filter `**`, `!docs/**`, plus `docs/third-party-license-report.md` (docs-only changes skip it) | `rust` and `gpu-contracts`: matrix Ubuntu + `macos-latest`; `media-encoding`: Ubuntu | `rust`: fmt, check, clippy `-D warnings`, `cargo test --workspace --all-targets`, Python tests, night-room fixture and review frames (Ubuntu leg), licence-text check (macOS leg only). `gpu-contracts`: `motion-render` tests and clippy with `--features gpu`. `media-encoding`: encoder checks |
| Export QA (`export-qa.yml`) | push to `main` / `kilsatstudio1.0`; PR touching 14 `motion-*` crates, `examples/**`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` or the workflow | macOS | Model-free G2 export scene, OTIO timeline, colour tags, ProRes guards |
| macOS practical preview (`macos-preview.yml`) | PR with path filter (`**` minus `docs/**`, `*.md` and `.github/**`; `docs/practical-testing.md`, the workflow and `.github/actions/**` still trigger); push to `main`, `kilsatstudio1.0`; manual (push and manual are never filtered) | macOS | Apple Silicon build of the preview app and inventory of the signed ZIP |
| Asset library (`asset-library.yml`) | PR with matching paths; push to `main`, `kilsatstudio1.0`, tags `v*` (unfiltered); manual | macOS | Asset library crates and generated library assets |
| iPad app (`ipad-app.yml`) | PR touching `apps/studio-ipad/**`, `crates/**`, `scripts/build_ipad_core.sh`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` or the workflow; push to `main`, `kilsatstudio1.0`, tags `v*`; manual | macOS | `motion-ffi` tests, iOS core build, xcodegen and Release `xcodebuild` for device and simulator |
| Screen slots (`screen-video.yml`) | PR touching the same 14 crates, `examples/**`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` or the workflow; push to `main`, `kilsatstudio1.0` | macOS | fmt, clippy and tests for the screen-slot crates, phone-video render |
| Stick studio asset pack (`stick-studio-preview.yml`) | PR or push (`main` and two `feat/stick-studio-*` branches) with matching paths (includes `crates/**`, `Cargo.toml`, `Cargo.lock`); manual | Ubuntu | Generated stick-studio assets are unchanged (`git diff --exit-code`), pack tests |
| Animation design contracts (`animation-plan.yml`) | PR with matching paths (`docs/automation/**`, `examples/automation/**`, two `tools/` files, the workflow); push to `main` / `kilsatstudio1.0` with the same paths; manual | Ubuntu | Animation plan checker and its tests |
| Reference voice selection (`reference-voice-selection.yml`) | PR or push (`main`, `kilsatstudio1.0`) with matching speech-script paths; manual | Ubuntu | Python tests for night-room real-speech scripts; no model needed |
| Koeta Studio release app (`macos-release-app.yml`) | push to `main`, `kilsatstudio1.0`, tags `v*`; manual | macOS | Release app build and package |
| English episode renders (`english-episode-previews.yml`) | push to `main` / `feat/english-kilsat-episodes` with matching paths; manual (downloads need `allow_downloads`) | macOS | English episode renders |
| Production season renders (`production-season-previews.yml`) | push to `main` / `feat/production-animation-pipeline` when `.github/production-render-request.json` or the workflow changes; manual | Ubuntu (`season-group`), macOS (`full-hd-mac-measurement`) | Season renders and a Full HD measurement |
| Real speech reference (`real-speech-reference.yml`) | manual only | `macos-latest` | Opt-in render with real Kokoro speech (see `docs/real-speech-reference-ci.md`) |
| Explicit Developer ID candidate (`macos-release.yml`) | manual only | macOS | Signing and optional notarization candidate |

Pushes to `main` therefore run the full set of workflows whose path filters
match, including the release and render workflows.

## Toolchain pin

`rust-toolchain.toml` pins channel `1.100.1` (profile `minimal`, components
rustfmt and clippy; #282). It also lists the cross-compile targets
`aarch64-apple-ios`, `aarch64-apple-ios-sim`, `aarch64-apple-darwin` and
`x86_64-apple-darwin` (#291): the pin overrides the `targets:` input of
`dtolnay/rust-toolchain`, so the targets must be in the file. The workflows
still call `dtolnay/rust-toolchain@stable`; per the PR descriptions the file
is what decides the compiler used by cargo (not re-verified in a run here).
The file is part of the cache key in `.github/actions/setup-rust-cache` and
of the path filters of `export-qa`, `screen-video` and `ipad-app`.

## macOS jobs per pull request event

Counted from the triggers above:

- Any PR that changes more than docs or CI files: `audio.yml` rust (macOS
  leg), `audio.yml` gpu-contracts (macOS leg), `macos-preview.yml`, plus
  `export-qa.yml` when it touches one of its crates, `examples/**` or the
  Cargo files = up to **4 macOS jobs** from these.
- Added by path: `ipad-app.yml` (any change under `crates/**` or the Cargo
  files), `screen-video.yml`, `asset-library.yml` (library paths) = up to
  **7 macOS jobs** for a broad code change.
- A docs-only PR (only `docs/**`, other `*.md`, or `.github/**` other than
  the workflow files above) starts none of these macOS jobs: `audio.yml`
  filters out `docs/**` (except the licence report) and `macos-preview.yml`
  filters out `docs/**`, `*.md` and `.github/**`. Path filters were read from
  the workflow files; the behaviour on a live PR was not re-run here.
- `audio.yml` pushes are limited to `main` and `kilsatstudio1.0`, so a feature
  branch with an open PR no longer starts a second `audio.yml` run.

## Concurrency

All PR-triggered workflows have a `concurrency` group keyed on the PR number
(or the ref). `audio`, `macos-preview`, `asset-library`, `ipad-app`,
`animation-plan` and `reference-voice-selection` cancel in progress only for
PR events; `export-qa`, `screen-video`, `stick-studio-preview` and the two
render workflows cancel in progress except on `main`.
`macos-release-app.yml` uses `cancel-in-progress: false`, so a newer push to
the same ref queues behind an older release-app run instead of replacing it.

## Reading results

- The PR "Checks" tab lists one entry per job; a matrix job appears as
  `rust (ubuntu-latest)` and `rust (macos-latest)`.
- A red job: open it, expand the first failed step. `audio.yml` clippy uses
  `-D warnings`, so any warning fails.
- Artifacts (night-room fixture and review frames, reports) are attached to
  the run page; `audio.yml` keeps them 14 days.
- A job cancelled with 0 steps and no runner assigned was never executed. It
  is not a code failure. It is either superseded by `cancel-in-progress` or
  gave up while queued.
- A skipped workflow (path filter) shows nothing on the PR; absence of a check
  does not mean it passed.

## Rerunning and cancelling

- Cancelled-without-runner jobs: wait until the whole run has completed, then
  `gh run rerun <run-id> --failed`. Rerunning while the run is still in
  progress is not accepted by GitHub, and reruns re-queue on the same shared
  macOS pool. Find ids with `gh run list --branch <branch>`.
- Cancel a superseded run: `gh run cancel <run-id>`. Most workflows cancel
  older PR runs of the same ref automatically; runs on `main` and
  `macos-release-app.yml` are not auto-cancelled.
- Do not cancel runs on `main`, tags or release workflows without a reason.

## Why macOS jobs queue

GitHub-hosted macOS runners come from a shared pool. A public repository
uses the free standard runners, which have limited capacity and no priority
(pool behaviour is GitHub's, not read from the repo; **unverified** here).
With up to 4 to 7 macOS jobs per code PR, one busy period can leave
jobs waiting for hours until they are cancelled. Fewer and narrower macOS jobs
is the only lever available in the repository.

## Licence-check gotcha

`python3 scripts/third_party_licenses.py --check` runs only in the macOS leg
of `audio.yml` `rust`, after `cargo fetch --locked`. The Ubuntu leg does not
run it. After any `Cargo.lock` change (including Dependabot bumps), run:

```sh
cargo fetch --locked && python3 scripts/third_party_licenses.py
```

and commit `THIRD-PARTY-LICENSES.txt` and `docs/third-party-license-report.md`
if they changed. Otherwise the macOS leg fails after a long queue.

## Branch protection recommendation

`main` currently has no branch protection (the GitHub API returns "Branch not
protected"). Suggested: require pull requests and, as required status checks,
only Ubuntu legs that always run, for example `rust (ubuntu-latest)`,
`gpu-contracts (ubuntu-latest)` and `media-encoding`. Do not require macOS
checks yet: with the queue behaviour above a required macOS job can block a
merge indefinitely. Keep macOS results as informational and check them before
merging changes that touch macOS behaviour. Path-filtered workflows must not
be marked required, since a skipped workflow never reports a status.

## Dependabot policy

`.github/dependabot.yml`: ecosystems `cargo` and `github-actions`, directory
`/`, weekly, at most 3 open PRs each. Each Cargo bump changes `Cargo.lock`, so
it starts the macOS jobs and needs the licence regeneration above. Merge them
one at a time, after CI has completed.

## Planned speedups

The `ci/*` speedup work (path filters, concurrency, shared Rust cache action
`.github/actions/setup-rust-cache`) was merged in #288. Not measured here:
actual queue times or run durations after the change. Further levers (not
done): branch protection with Ubuntu-only required checks (see above).
