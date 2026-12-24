# CI guide

This describes the CI as defined by the files in `.github/workflows/` on
`main` at the time of writing. Statements were checked against those files;
anything not verifiable from the repository is marked **(unverified)**.

## Workflows

The repository is public. `Ubuntu` means `ubuntu-latest`; `macOS` means
`macos-15` unless noted. "PR" is a `pull_request` event.

| Workflow (file) | Triggers | Runner | What it verifies |
| --- | --- | --- | --- |
| Audio foundation (`audio.yml`) | every `push` (any branch) and every PR, no path filter | `rust` and `gpu-contracts`: matrix Ubuntu + `macos-latest`; `media-encoding`: Ubuntu | `rust`: fmt, check, clippy `-D warnings`, `cargo test --workspace --all-targets`, Python tests, night-room fixture and review frames (Ubuntu leg), licence-text check (macOS leg only). `gpu-contracts`: `motion-render` tests and clippy with `--features gpu`. `media-encoding`: encoder checks |
| Export QA (`export-qa.yml`) | push to `main`; every PR, no path filter | macOS | Model-free G2 export scene, OTIO timeline, colour tags, ProRes guards |
| macOS practical preview (`macos-preview.yml`) | every PR (no path filter); push to `main`, `kilsatstudio1.0`; manual | macOS | Apple Silicon build of the preview app and inventory of the signed ZIP. No `concurrency` block |
| Asset library (`asset-library.yml`) | PR with matching paths; push to `main`, `feat/asset-library` with the same paths; manual | macOS | Asset library crates and generated library assets |
| iPad app (`ipad-app.yml`) | PR touching `apps/studio-ipad/**`, `crates/**`, `scripts/build_ipad_core.sh`, `Cargo.lock` or the workflow; push to `main`, `kilsatstudio1.0`, tags `v*`; manual | macOS | `motion-ffi` tests, iOS core build, xcodegen and Release `xcodebuild` for device and simulator |
| Screen slots (`screen-video.yml`) | PR touching `motion-rig/script/scene/render/export` crates, `examples/stick-studio/hand-props.json` or the workflow; push to `main` | macOS | fmt, clippy and tests for the screen-slot crates, phone-video render |
| Stick studio asset pack (`stick-studio-preview.yml`) | PR or push (`main` and two `feat/stick-studio-*` branches) with matching paths (includes `crates/**`, `Cargo.lock`); manual | Ubuntu | Generated stick-studio assets are unchanged (`git diff --exit-code`), pack tests |
| Animation design contracts (`animation-plan.yml`) | PR or push with matching paths (`docs/automation/**`, `examples/automation/**`, two `tools/` files); manual | Ubuntu | Animation plan checker and its tests |
| Reference voice selection (`reference-voice-selection.yml`) | PR or push with matching speech-script paths; manual | Ubuntu | Python tests for night-room real-speech scripts; no model needed |
| Koeta Studio release app (`macos-release-app.yml`) | push to `main`, `kilsatstudio1.0`, tags `v*`; manual | macOS | Release app build and package |
| English episode renders (`english-episode-previews.yml`) | push to `main` / `feat/english-kilsat-episodes` with matching paths; manual (downloads need `allow_downloads`) | macOS | English episode renders |
| Production season renders (`production-season-previews.yml`) | push to `main` / `feat/production-animation-pipeline` when `.github/production-render-request.json` changes; manual | Ubuntu (`season-group`), macOS (`full-hd-mac-measurement`) | Season renders and a Full HD measurement |
| Real speech reference (`real-speech-reference.yml`) | manual only | `macos-latest` | Opt-in render with real Kokoro speech (see `docs/real-speech-reference-ci.md`) |
| Explicit Developer ID candidate (`macos-release.yml`) | manual only | macOS | Signing and optional notarization candidate |

Pushes to `main` therefore run the full set of workflows whose path filters
match, including the release and render workflows.

## macOS jobs per pull request event

Counted from the triggers above:

- Always, whatever files change (including docs-only): `audio.yml` rust
  (macOS leg), `audio.yml` gpu-contracts (macOS leg), `export-qa.yml`,
  `macos-preview.yml` = **4 macOS jobs**.
- Added by path: `ipad-app.yml` (any change under `crates/**` or
  `Cargo.lock`), `screen-video.yml` (five crates), `asset-library.yml`
  (library paths) = up to **7 macOS jobs** for a broad code change.
- `audio.yml` triggers on bare `push` as well as PR, so pushing a branch that
  has an open PR starts a second `audio.yml` run (2 more macOS jobs, plus
  Ubuntu jobs). The concurrency group uses `github.ref`, which differs
  between the push (`refs/heads/...`) and the PR (`refs/pull/N/merge`), so
  the two runs do not cancel each other.

Concurrency with `cancel-in-progress: true` exists in `audio`, `export-qa`,
`asset-library`, `ipad-app`, `screen-video`, `stick-studio-preview`,
`macos-release-app` and the two render workflows. A new push to the same ref
cancels the older run of that workflow. `macos-preview.yml` has none.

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
  older runs of the same ref automatically; `macos-preview.yml` and the
  `push`+PR duplicates of `audio.yml` are the cases to cancel by hand.
- Do not cancel runs on `main`, tags or release workflows without a reason;
  `macos-release-app.yml` also has `cancel-in-progress: true`, so a newer push
  to the same ref replaces an older release-app run.

## Why macOS jobs queue

GitHub-hosted macOS runners come from a shared pool. A public repository
uses the free standard runners, which have limited capacity and no priority
(pool behaviour is GitHub's, not read from the repo; **unverified** here).
With 4 to 7 macOS jobs per PR plus push duplicates, one busy period leaves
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

Work is in progress on local `ci/*` branches (for example `ci/audio`,
`ci/export-screen`, `ci/macos-preview`, `ci/misc`, `ci/previews`,
`ci/rust-cache`). None is merged into `main`; this document describes `main`
and must be updated when they land.
