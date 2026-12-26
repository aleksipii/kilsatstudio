# Studio redesign — phase 1 brief (research, audit and design only)

No production code in this phase. Work ends at an owner approval gate.

## Target
Original adult-sitcom 2D animation: flat colours, clean outlines, limited animation, held poses, snappy gestures, simple
readable mouths, static layered backgrounds, wide / two-shot / close-up with hard cuts, comedic pauses. Do not reproduce or
closely imitate any existing show's characters, designs, backgrounds, voices or music.

The owner wants: write lines, pick characters, voices and backgrounds, get an episode over one minute in under ten minutes,
without seeing YAML, JSON or file paths. UI language is Finnish. Offline; no LLM or cloud service at runtime.

## Shared art contract (characters and backgrounds must match)
- Canvas 1920 x 1080, ground line y = 940.
- Flat fills, no gradients. Outline #1c1a22, 6 px at canvas scale (backgrounds: 4 px, lower contrast than characters).
- Standing adult height 480-620 px; eye line differs per character so silhouettes read apart.
- Flat one-step shadow is allowed; light from upper left.

## File ownership (one writer per path)
| Path | Owner |
| --- | --- |
| docs/design/ui-audit.md | UI audit agent |
| docs/research/pro-studio-workflow.md | workflow research agent |
| docs/research/rules-and-blocks.md | rules agent |
| docs/design/concepts/characters/ | character agent |
| docs/design/concepts/backgrounds/ | background agent |
| everything else | orchestrator |

## Acceptance
- Claims about the app cite code (path:line) or the screenshot docs/design/screens/current-main.png. Docs alone are not evidence.
- External claims cite a URL that was actually opened. Never use Storytold source.
- Art is judged from rendered PNGs that the author looked at.
- Say what was not verified.
