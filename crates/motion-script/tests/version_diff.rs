use motion_script::version_diff::{
    compare_versions, ChangeKind, LineChange, LineField, ShotField, VersionDiff, MAX_DIFF_LINES,
};

/// A screenplay from `(scene id, events, camera keys)`.
fn script(scenes: &[(&str, &[String], &str)]) -> String {
    let mut s = String::from(
        "project: {title: Diff, fps: 24, width: 1280, height: 720}\n\
         characters:\n  ana: {asset: builtin:ana, voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1}}\n  \
         bo: {asset: builtin:bo, voice: {provider: kokoro, preset: af_heart, language: en-us, speed: 1}}\nscenes:\n",
    );
    for (id, events, camera) in scenes {
        s += &format!("  - id: {id}\n    duration: 30\n");
        if !camera.is_empty() {
            s += &format!("    composition: {{camera: [{camera}]}}\n");
        }
        s += "    events:\n";
        for event in *events {
            s += &format!("      - {event}\n");
        }
        if events.is_empty() {
            s = s.trim_end_matches("events:\n").to_owned() + "events: []\n";
        }
    }
    s
}
fn say(at: f64, actor: &str, text: &str) -> String {
    format!("{{type: speak, at: {at}, actor: {actor}, text: '{text}'}}")
}
fn walk(at: f64, actor: &str, x: f64) -> String {
    format!("{{type: move, at: {at}, actor: {actor}, x: {x}, y: 500, duration: 1}}")
}
fn one(events: &[String]) -> String {
    script(&[("room", events, "")])
}
fn diff(old: &str, new: &str) -> VersionDiff {
    let a = compare_versions(old, new).unwrap();
    assert_eq!(a, compare_versions(old, new).unwrap(), "deterministic");
    a
}
fn text(change: &LineChange) -> &str {
    let line = change.new.as_ref().or(change.old.as_ref()).unwrap();
    &line.text
}

#[test]
fn equal_versions_and_reformatting_are_empty() {
    let source = one(&[say(1.0, "ana", "Hello there")]);
    assert!(diff(&source, &source).is_empty());
    assert!(diff(&source, &format!("# a comment\n{source}")).is_empty());
}

#[test]
fn inserting_and_removing_lines_leaves_neighbours_alone() {
    let a = say(1.0, "ana", "First");
    let b = say(5.0, "bo", "Second");
    let c = say(9.0, "ana", "Third");
    let added = diff(
        &one(&[a.clone(), c.clone()]),
        &one(&[a.clone(), b, c.clone()]),
    );
    assert_eq!(added.lines.len(), 1);
    assert_eq!(added.lines[0].kind, ChangeKind::Inserted);
    assert_eq!(text(&added.lines[0]), "Second");
    assert_eq!(added.lines[0].new.as_ref().unwrap().number, 2);
    let removed = diff(&one(&[a.clone(), c.clone()]), &one(&[c]));
    assert_eq!(removed.lines.len(), 1);
    assert_eq!(removed.lines[0].kind, ChangeKind::Removed);
    assert_eq!(text(&removed.lines[0]), "First");
}

#[test]
fn edits_name_the_fields() {
    let old = one(&[
        say(1.0, "ana", "We leave at noon"),
        say(5.0, "bo", "Why"),
        say(9.0, "ana", "Because"),
    ]);
    let new = one(&[
        say(1.0, "ana", "We leave at midnight"),
        say(5.0, "ana", "Why"),
        say(10.0, "ana", "Because"),
    ]);
    let d = diff(&old, &new);
    let fields: Vec<_> = d.lines.iter().map(|c| c.fields.clone()).collect();
    assert_eq!(
        fields,
        [
            vec![LineField::Text],
            vec![LineField::Speaker],
            vec![LineField::Timing],
        ]
    );
    assert!(d
        .lines
        .iter()
        .all(|c| c.kind == ChangeKind::Changed && !c.moved));
}

#[test]
fn a_rewritten_line_at_the_same_moment_is_one_edit() {
    let d = diff(
        &one(&[say(1.0, "ana", "Good morning")]),
        &one(&[say(1.0, "ana", "Get out")]),
    );
    assert_eq!(d.lines.len(), 1);
    assert_eq!(d.lines[0].kind, ChangeKind::Changed);
}

#[test]
fn unrelated_lines_are_a_removal_and_an_insertion() {
    let d = diff(
        &one(&[say(1.0, "ana", "Good morning")]),
        &one(&[say(8.0, "bo", "Get out")]),
    );
    let kinds: Vec<_> = d.lines.iter().map(|c| c.kind).collect();
    assert_eq!(kinds, [ChangeKind::Removed, ChangeKind::Inserted]);
}

#[test]
fn repeated_lines_survive_a_shift() {
    let d = diff(
        &one(&[say(1.0, "ana", "Yes"), say(3.0, "ana", "Yes")]),
        &one(&[say(3.0, "ana", "Yes"), say(5.0, "ana", "Yes")]),
    );
    assert_eq!(d.lines.len(), 2);
    assert!(d
        .lines
        .iter()
        .all(|c| !c.moved && c.fields == [LineField::Timing]));
}

#[test]
fn a_reorder_marks_only_the_line_that_moved() {
    let old = one(&[
        say(1.0, "ana", "Alpha"),
        say(5.0, "bo", "Bravo"),
        say(9.0, "ana", "Charlie"),
    ]);
    let new = one(&[
        say(1.0, "ana", "Charlie"),
        say(5.0, "ana", "Alpha"),
        say(9.0, "bo", "Bravo"),
    ]);
    let d = diff(&old, &new);
    let moved: Vec<_> = d.lines.iter().filter(|c| c.moved).map(text).collect();
    assert_eq!(moved, ["Charlie"]);
}

#[test]
fn a_line_moved_to_another_scene_is_a_move() {
    let line = [say(1.0, "ana", "Carry me")];
    let old = script(&[("one", &line, ""), ("two", &[], "")]);
    let new = script(&[("one", &[], ""), ("two", &line, "")]);
    let d = diff(&old, &new);
    assert_eq!(d.lines.len(), 1);
    assert!(d.lines[0].moved);
    assert_eq!(d.lines[0].fields, [LineField::Scene]);
}

/// Three shots: cuts at 10 s and 20 s.
const CUTS: &str = "{at: 0, x: 0, y: 0, zoom: 1}, {at: 9.99, x: 0, y: 0, zoom: 1}, \
    {at: 10, x: 0, y: 0, zoom: 2}, {at: 19.99, x: 0, y: 0, zoom: 2}, \
    {at: 20, x: 0, y: 0, zoom: 1.5}";

#[test]
fn a_move_target_changes_only_its_shot() {
    let old = script(&[("room", &[walk(12.0, "bo", 300.0)], CUTS)]);
    let new = script(&[("room", &[walk(12.0, "bo", 900.0)], CUTS)]);
    let d = diff(&old, &new);
    assert!(d.lines.is_empty());
    assert_eq!(d.shots.len(), 1);
    assert_eq!(d.shots[0].fields, [ShotField::Actions]);
    assert_eq!(d.shots[0].new.as_ref().unwrap().id, "room/020");
}

#[test]
fn a_new_cut_does_not_flag_the_renumbered_shots() {
    let events = [say(21.0, "ana", "Last shot")];
    let old = script(&[("room", &events, CUTS)]);
    let split = CUTS.replace(
        "{at: 10, ",
        "{at: 10, x: 0, y: 0, zoom: 3}, {at: 14.99, x: 0, y: 0, zoom: 3}, {at: 15, ",
    );
    let d = diff(&old, &script(&[("room", &events, &split)]));
    // The 10–20 s shot became two; the last one is renumbered but unchanged.
    let kinds: Vec<_> = d.shots.iter().map(|c| c.kind).collect();
    assert_eq!(kinds.len(), 2, "{:?}", d.shots);
    assert!(kinds.contains(&ChangeKind::Inserted));
    assert!(d
        .shots
        .iter()
        .all(|c| c.old.as_ref().is_none_or(|s| s.id != "room/030")));
}

#[test]
fn inserted_and_removed_scenes_are_inserted_and_removed_shots() {
    let a = [say(1.0, "ana", "Here")];
    let b = [say(1.0, "bo", "There")];
    let short = script(&[("one", &a, "")]);
    let long = script(&[("one", &a, ""), ("two", &b, "")]);
    let d = diff(&short, &long);
    assert_eq!(d.shots.len(), 1);
    assert_eq!(d.shots[0].kind, ChangeKind::Inserted);
    let d = diff(&long, &short);
    assert_eq!(d.shots.len(), 1);
    assert_eq!(d.shots[0].kind, ChangeKind::Removed);
}

#[test]
fn swapped_scenes_are_one_moved_shot() {
    let a = [say(1.0, "ana", "Here")];
    let b = [say(1.0, "bo", "There")];
    let d = diff(
        &script(&[("one", &a, ""), ("two", &b, "")]),
        &script(&[("two", &b, ""), ("one", &a, "")]),
    );
    assert_eq!(d.shots.len(), 1);
    assert!(d.shots[0].moved && d.shots[0].fields.is_empty());
    assert_eq!(d.lines.len(), 1);
    assert!(d.lines[0].moved && d.lines[0].fields.is_empty());
}

#[test]
fn project_changes_are_reported_outside_scenes() {
    let old = one(&[say(1.0, "ana", "Hi")]);
    let d = diff(&old, &old.replace("title: Diff", "title: Other"));
    assert!(d.outside_scenes_changed && d.lines.is_empty() && d.shots.is_empty());
}

#[test]
fn bad_input_and_too_many_lines_are_errors() {
    let good = one(&[say(1.0, "ana", "Hi")]);
    assert!(compare_versions(&good, "scenes: [").is_err());
    let many: Vec<String> = (0..=MAX_DIFF_LINES).map(|_| say(1.0, "ana", "x")).collect();
    let error = compare_versions(&good, &one(&many)).unwrap_err();
    assert!(!error.to_string().is_empty());
}
