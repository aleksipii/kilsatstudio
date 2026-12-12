# Artwork rendering and export

The native artwork editor and scene export use the persisted `motion-art::Document`.
Visible background layers draw before procedural characters and foreground layers
after them, in document order within each plane. Optional half-open intervals use
`EvaluatedScene.time` from the same validated scene/sample clock. Layers are not
interleaved between individual characters. Hidden actor attachments are
hidden with their actor. Actor attachments inherit actor translation only. A bone-attached
layer (`bone`) follows the actor's root pose composed with that bone's
evaluated frame (`ActorPose::bones`), so it turns, scales and dangles with the
bone; `motion_render::art_layer_transform` is the one placement rule used by the
SVG export path, the GPU command path, the composited desktop preview and the
editor's mask brush. The direct egui painter does not draw bone layers; scenes
with them use the composited preview.

Images support PNG/JPEG local assets. `motion-art` checks encoded sizes and header
dimensions, decodes off the UI thread, and canonicalizes to PNG. SVG contains only
embedded PNG data URIs, never external image references or user-supplied SVG markup.
Rectangle clipping is scoped per layer, including strokes and images. Color alpha,
layer opacity, scene opacity, camera zoom/offset and canvas letterboxing apply in
the same order as the native preview.

`motion_render::render_svg_with_art` accepts the evaluated scene, output dimensions,
viseme mouths, selected scene ID, artwork document and decoded image map. Existing
render APIs preserve their previous output when artwork is absent. Export accepts
`ArtContext` through `export_scene_with_art`, `export_png_scene_with_art`, and
`export_mp4_scene_with_art`; old export APIs remain available. Every format uses
the existing bounded scheduler and `floor(frame * 24000 / fps)` sample clock.
The resvg `raster-images` feature is enabled so embedded images appear in PNG and
MP4 output, rather than only in SVG.

The `motion-export` `render_scene` example accepts either MotionScript YAML or a
`.kilsat` project as its first argument. Project image references resolve relative
to the project file with canonical root-containment checks. Loading and export are
blocking operations and must run off the native UI event loop. MP4 still requires
a caller-selected absolute local FFmpeg path; no encoder/model download occurs.

Export rejects more than 32 MiB of encoded image resources, 16 million decoded
image pixels, four million art layer/point visits across the sequence or one
million keyframe evaluation visits. Existing frame/output/raster budgets also
apply. Individual SVG frames have a 48 MiB artwork budget. Tests export embedded
images, rectangular clips and strokes and inspect the resulting raster pixels.
These checks establish deterministic compositing, not Mac GPU or physical display
validation.

Timed resources are decoded by the existing bounded background loader, not at
each visibility transition. Export preflights visible image resources even when
their interval begins after frame zero, and rejects intervals beyond the selected
scene before creating output. Raster regressions inspect background, foreground
and actor pixels on the exact start/end frames. This supplies timed scene images,
not image crossfades or transitions between separate scenes.
