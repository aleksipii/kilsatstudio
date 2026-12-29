# Koeta Studio – product review and development plan

[Agent assignments and acceptance tests for K01–K40 (Finnish)](../quality/README.md)

[Suomi](product-review.fi.md) · 28 December 2026 · Baseline `d27ef5c`

## Recommendation and first task

Continue development. Koeta’s strongest use case is producing short episodes with dialogue on a Mac. A solo creator can reuse characters, voices and locations across episodes and refine automatic direction by hand. Test this first with writers, video creators and teachers. Willingness to pay remains unknown.

**Start with K01.** Save a project and edit one line. Quit from the Dock, cancel and confirm the edit remains. Repeat, save on exit and reopen. Record macOS version, hardware, app revision, expected and actual results. If reproduced, scope the first fix to quitting and add a regression test.

The first product target is a personal MP4 with sound within ten minutes on a configured Mac. Time speech installation separately. Open an issue for each ID as needed after checking [current progress](../master-progress.md). The tables are proposals with matching IDs in both languages.

## Evidence and limits

The earlier qualitative review gave Koeta 6.5–7/10 overall, 9/10 for engineering foundations, 6/10 for the interface, 5/10 for speech and lip-sync readiness and 4/10 for release readiness. These are reviewer judgments based on code, documentation, a screenshot and public sources. No new user, listening, hardware or performance tests were run.

- The [production pipeline](../production-integration.md) connects MotionScript, editable timelines, characters, cameras and audio. Preserve shared preview and export timing. The documented streaming MP4 profile supports up to 1920 × 1080, 24 fps and 60 seconds.
- The [first-run test](../first-run-test.md) used default text and silent PNG export. In the [export screenshot](../design/screens/no-paths-after-export.png), audio preparation requires another view and two characters appear to overlap. Check multiple projects.
- The [speech study](../lipsync-measurement-2026-12.md) produced 40 English utterances with two voices. Model timestamps proved unreliable as a reference. A Finnish Piper example worked from the command line. The x86_64 Rhubarb build remained untested without Rosetta.
- [Captions](../captions.md) render into frames. [OTIO export](../../crates/motion-export/src/otio.rs) exists in the library. Check desktop exposure before designing new implementations. Reuse the [31 Finnish and three English examples](../../README.md) for comparisons.

## Development tasks and acceptance criteria

P0 covers reliability and release. P1 covers creative work and series production. Select P2 work based on user feedback. Record actual results, evidence and remaining limits for each trial.

| ID | Priority | Task | Acceptance check |
| --- | --- | --- | --- |
| K01 | P0 | Quit | Window close, Cmd+Q and Dock offer save, discard and cancel. Failed saves keep edits open. |
| K02 | P0 | Recovery | Interrupt a disposable project. Recover edits and verify discarded work stays discarded. |
| K03 | P0 | Finnish speech | Select Piper in the app. Review names, numbers, long vowels and double consonants. |
| K04 | P0 | English speech | Review three Kokoro voices. A missing model offers WAV import and a clear error. |
| K05 | P0 | Apple Silicon | Check timing on a physical Mac. Identify missing dependencies and offer manual editing. |
| K06 | P0 | Mouth timing | Measure 500 transitions over 50 sentences against independent manual annotations. Report median, p95 and viewer ratings by language. |
| K07 | P0 | Spoken export | Prepare speech from Export without typing paths. Verify picture and audio in an external player. |
| K08 | P0 | Onboarding | Run the study below. Log stalls, assistance and times. |
| K09 | P0 | Visual quality | Review dialogue, physical comedy and silent emotion. Log obscured faces, sliding feet and unclear gestures. |
| K10 | P0 | Offline | Install resources with consent. Disconnect and export both languages from the packaged app. |
| K11 | P0 | Licensing | Record shipped revisions, terms and notices. Resolve the seven tracked items or exclude affected assets. |
| K12 | P0 | Distribution | Test the Developer ID signed and notarized package on a clean Mac. |
| K13 | P1 | Screenplay | Write dialogue without YAML. Flag unsupported commands for correction. |
| K14 | P1 | Direction | Inspect rule origins and remove a suggestion. Regeneration preserves manual edits. |
| K15 | P1 | Listening | The listener reacts to speech and pauses without repetitive nodding. |
| K16 | P1 | Gaze | Gaze tracks the speaker after repositioning. |
| K17 | P1 | Expressions | Viewers recognize emotion without sound. Supported voice controls are labeled separately. |
| K18 | P1 | Characters | The same original character retains proportions in front, three-quarter and profile views. |
| K19 | P1 | Locations | Reuse a room in another episode. Evening lighting preserves furniture placement. |
| K20 | P1 | Framing | Warn about covered faces and off-screen action. Respect camera locks. |
| K21 | P1 | Microphone | Record a line, listen and accept or discard the take. |
| K22 | P1 | Aspect ratios | Export one scene in 16:9, 9:16 and 1:1 and check captions. |
| K23 | P1 | Captions | Edit breaks, speakers and sound cues. Open SRT and WebVTT in a player. |
| K24 | P1 | Pronunciation | Correct a name and regenerate only affected lines. |
| K25 | P1 | PSD and Fresco | Test the creator’s sample. Compare layers with the original and report unsupported features. |
| K26 | P1 | Long export | Measure memory and start/end sync on an export longer than a minute. |
| K27 | P1 | Series | Share cast, voice and location across two episodes. Keep the prior version accessible. |
| K28 | P2 | Batch export | Resume without repeating finished episodes. |
| K29 | P2 | Continuity | Detect costume or voice changes and allow intentional exceptions. |
| K30 | P2 | Reframing | Keep the speaker in portrait framing and preserve locked shots. |
| K31 | P2 | Face capture | Preview a local take before applying. Discard preserves the original. |
| K32 | P2 | Audio stems | Export dialogue and effects with matching start times. |
| K33 | P2 | Mixer | Compare mute and levels in preview and export. |
| K34 | P2 | 4K | Measure memory, duration and cancellation at 3840 × 2160. |
| K35 | P2 | Versions | Show changed lines and shots between saves. |
| K36 | P2 | Comments | Navigate from a comment to its frame after restart. |
| K37 | P2 | Approvals | Flag a changed approved shot for review. |
| K38 | P2 | Editing | Open OTIO in an external editor and check cuts and media links. |
| K39 | P2 | Interaction | Pass a prop between characters without a visible jump. |
| K40 | P2 | Local language model | Compare correction time with rule-based parsing. Keep the model-free workflow. |

## Scene and usability study

Aino enters the room looking tired. Rane notices and asks what is wrong. Aino sighs and sits down. Start wide, turn Rane’s gaze toward Aino and cut to a medium shot. Pause before the sigh. Let the creator lock the shot, adjust the pause and regenerate direction. Verify that edits survive export.

Recruit five beginners, five video creators and five animators or illustrators. Give tasks without instructions. Ask participants to animate a wave and a personal line, export video, add a conversation partner, change a voice, correct text, add a location and close-up, then reopen the saved project. Check keyboard navigation, VoiceOver and contrast separately.

Targets from start are motion under 2 min, speech under 5 min, spoken video under 10 min and dialogue under 15 min. Report counts by group and reasons for stopping. In a larger study target 90% independent success and at least 4/5 each for intelligibility, natural movement and satisfaction. Investigate every data loss and export failure.

## Benchmarks and sources

- [Vyond Go](https://help.vyond.com/hc/en-us/articles/17215758029460-Using-Vyond-Go-Text-to-video) and [AniMaster](https://arxiv.org/abs/2609.00346) inform text-to-video editing. Measure correction time alongside first draft time.
- Compare mouth editing, artwork import and rigging with [Adobe Character Animator](https://helpx.adobe.com/adobe-character-animator/desktop/introduction/keyboard-shortcuts.html), [Cartoon Animator](https://manual.reallusion.com/Cartoon-Animator/) and [Moho](https://moho.lostmarble.com/products/moho-debut-14).
- Compare editing interchange, timing, audio references and staging with [Storyboard Pro](https://docs.toonboom.com/help/storyboard-pro-24/storyboard/reference/dialogs/export-edl-aaf-xml-window.html), [OpenToonz](https://opentoonz.readthedocs.io/en/latest/working_in_xsheet.html), [Krita](https://docs.krita.org/en/reference_manual/audio_for_animation.html) and [Blender](https://docs.blender.org/manual/en/latest/grease_pencil/).
- Use [GENEA](https://svito-zar.github.io/papers/yoon2022genea.pdf) to separate naturalness from gesture appropriateness. Review scenes with KAVI’s [camera angles](https://elokuvapolku.kavi.fi/alapolku/kuvakulmat/) and [sound](https://elokuvapolku.kavi.fi/alapolku/musiikki-ja-aani/) materials.
- Use [Papunet](https://papunet.net/saavutettavuus/ohjeita-ja-oppaita/saavutettavuuden-arviointi/kayttajatestaaminen/), [Apple Accessibility Inspector](https://developer.apple.com/documentation/accessibility/accessibility-inspector/), [W3C](https://www.w3.org/WAI/media/av/captions/) and [Finnish captioning guidance](https://kieliasiantuntijat.fi/wp/wp-content/uploads/2021/01/Ohjelmatekstitysten_laatusuositukset_web-versio.pdf) for usability and accessibility reviews.
- Check distribution against the [release checklist](../release-checklist.md) and [Apple guidance](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).
