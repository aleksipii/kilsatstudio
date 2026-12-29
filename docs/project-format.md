# Kilsat project format v2 (reads v1)

A `.kilsat` file is UTF-8 JSON with three required fields:

```json
{"format_version":2,"source":"characters: {}\nscenes: [{id: intro, duration: 2, events: []}]\n","assets":[],"art":{"layers":[]}}
```

`source` stores the exact MotionScript YAML string, including comments and
whitespace. Saving and loading the document does not normalize this source.
Structured screenplay edits separately normalize YAML and participate in desktop
Undo/Redo. The shared `motion-script` parser validates every loaded/saved source.
Version 1 documents migrate explicitly to version 2 with empty artwork while
preserving exact source and assets. Version 2 requires the artwork field. Unknown
fields, malformed documents and unsupported future versions fail explicitly; no
artwork is silently discarded. See [art-format](art-format.md).

Each optional inventory entry is an object with `id`, `path` and `kind`.
Identifiers are unique, nonblank and at most 256 bytes. `kind` is `image`, `audio`
or `other`; it describes inventory rather than validating file contents. Paths
use slash-separated relative components; absolute paths, traversal, empty
components, backslashes, drive prefixes and control characters are rejected.
Assets are external files, never embedded or downloaded. Inventory identifiers
are not automatically substituted into screenplay asset strings by this metadata format.

Documents are limited to four MiB, source to one MiB, and inventory to 4096
entries; each asset path is at most 4096 bytes. Desktop editing may impose its
existing smaller screenplay budget. File loads read at most the document limit
plus one byte. Missing external assets do not prevent document recovery; explicit
resolution reports the filesystem error.

`resolve_asset(project_path, asset)` resolves existing regular files relative to
the document's canonical parent directory and rejects canonical targets outside
that directory, including symlink escapes. It returns a path, not a held file
handle: concurrent filesystem replacement after resolution remains a caller
concern. Loading JSON alone never opens assets.

`save_atomic` validates and encodes before touching the destination, writes an
exclusively created temporary file in the same directory, syncs its contents and
renames it over the destination. Errors remove the temporary file and retain the
previous destination. If a platform cannot replace atomically, saving fails
rather than deleting the previous document. Parent-directory crash durability is
not guaranteed; concurrent saves use last-successful-rename behavior.

The MotionScript lifecycle APIs add/duplicate/remove scenes and add/remove
characters as complete validated source transactions. Scene duplication copies
events with a unique new scene identifier. Removing the final scene is rejected.
Character removal is rejected while any scene event still references that
character. These operations do not rewrite asset files or run speech synthesis.

A project whose screenplay rules use `priority` or `enabled`
([animation rules](animation-rules.md)) is saved with `format_version: 4`, so a
build that does not know the keys rejects it by version. Every other project is
saved as before (version 2, or 3 for bone layers and character recipes).

A project with an approved shot that stores a content digest
(`production.shots.<id>.approved_digest`, written when a shot is set to `done`)
is saved with `format_version: 5`, so a build without approval digests rejects
it by version. Approvals made before digests existed have none, keep their old
version and are never flagged as changed.

A project with a locked scene camera (`composition.camera_lock: true`) is saved
with `format_version: 6`, so a build without camera locks rejects it by version
instead of rebuilding or reframing the scene. Unlocking every scene returns the
project to its previous version.

A lock covers the whole camera track of one scene, so all of its shots. While
it is on, shot buttons and the composition editor do not change the camera, rule
cameras are reported as suppressed, and a new story build keeps the locked track
for the scene with the same id. A build that lacks that scene, or makes it
shorter than the last locked key, is refused and the project stays unchanged.
Locking writes current rule camera keys into the track so the picture does not
change. Editing the screenplay text by hand can still change or remove the lock.
