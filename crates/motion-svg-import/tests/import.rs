use motion_rig::{ActingInput, FaceView, RigDefinition};
use motion_svg_import::{
    import_svg, import_svg_file, naming, Code, ImportError, ImportOptions, Severity, UnknownGroups,
};

const VALID: &[u8] = include_bytes!("fixtures/valid_puppet.svg");

fn rejected(svg: &[u8]) -> Vec<motion_svg_import::Diagnostic> {
    match import_svg(svg, &ImportOptions::default()) {
        Err(ImportError::Rejected(list)) => list,
        other => panic!("odotettiin hylkäys, saatiin {other:?}"),
    }
}

fn codes(list: &[motion_svg_import::Diagnostic]) -> Vec<Code> {
    list.iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code)
        .collect()
}

#[test]
fn valid_puppet_becomes_an_acting_rig() {
    let draft = import_svg(VALID, &ImportOptions::default()).unwrap();
    let rig = &draft.rig;
    let parts: Vec<&str> = rig.parts.iter().map(|p| p.id.as_str()).collect();
    for expected in [
        "head",
        "body",
        "hair",
        "eye_l",
        "eye_r",
        "pupil_l",
        "pupil_r",
        "mouth",
        "upper_arm_l",
        "forearm_l",
        "hand_l",
        "upper_arm_r",
        "thigh_l",
        "thigh_r",
    ] {
        assert!(parts.contains(&expected), "{expected} puuttuu: {parts:?}");
    }
    // Draw order follows the document: legs, body, arms, then the head group.
    let at = |id: &str| parts.iter().position(|p| *p == id).unwrap();
    assert!(
        at("thigh_l") < at("body")
            && at("body") < at("upper_arm_l")
            && at("upper_arm_l") < at("head")
    );
    let mouth = rig.parts.iter().find(|p| p.id == "mouth").unwrap();
    let mut shapes: Vec<&str> = mouth.variants.keys().map(String::as_str).collect();
    shapes.sort_unstable();
    assert_eq!(shapes, ["a", "closed", "o"]);
    let map = &rig.visemes.as_ref().unwrap().map;
    assert_eq!(map.get("a").map(String::as_str), Some("a"));
    let eyes = rig.eyes.as_ref().unwrap();
    assert_eq!(eyes.pupils, ["pupil_l", "pupil_r"]);
    assert_eq!(eyes.blink.as_ref().unwrap().parts, ["eye_l"]);
    // Missing legs/arms would warn; here the right leg exists, all limbs are present.
    assert!(draft
        .diagnostics
        .iter()
        .all(|d| d.code != Code::MissingLimb));

    let prepared = rig.prepare().unwrap();
    // Arms and legs form the standard limb chains.
    prepared.stick_limbs().unwrap();
    for view in [FaceView::Front, FaceView::Side] {
        let input = ActingInput {
            emotion: "neutral",
            blink: true,
            view,
            hands: [None, None],
        };
        prepared.evaluate_acting(&[], input).unwrap();
    }
    let svg = draft.preview_svg().unwrap();
    assert!(svg.starts_with("<svg") && svg.contains("id=\"head\""));
}

#[test]
fn output_is_deterministic_and_round_trips_through_yaml() {
    let a = import_svg(VALID, &ImportOptions::default()).unwrap();
    let b = import_svg(VALID, &ImportOptions::default()).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.to_yaml(), b.to_yaml());
    assert_eq!(a.preview_svg().unwrap(), b.preview_svg().unwrap());
    let back: RigDefinition = serde_yaml::from_str(&a.to_yaml()).unwrap();
    assert_eq!(back, a.rig);
}

#[test]
fn missing_head_is_a_required_part_error_in_finnish() {
    let list = rejected(include_bytes!("fixtures/missing_head.svg"));
    let missing: Vec<_> = list
        .iter()
        .filter(|d| d.code == Code::MissingPart)
        .collect();
    assert_eq!(missing.len(), 1);
    assert!(missing[0].message.contains("pää") && missing[0].message.contains("head"));
}

#[test]
fn duplicate_names_are_rejected_across_languages() {
    let list = rejected(include_bytes!("fixtures/duplicate.svg"));
    assert_eq!(codes(&list), [Code::DuplicateGroup]);
    assert!(list[0].message.contains("head") && list[0].message.contains("paa"));
}

#[test]
fn unknown_group_is_reported_never_ignored() {
    let svg = include_bytes!("fixtures/unknown_group.svg");
    let list = rejected(svg);
    assert_eq!(codes(&list), [Code::UnknownGroup]);
    assert!(list[0].message.contains("taustakuva_koriste"));
    let lenient = ImportOptions {
        unknown_groups: UnknownGroups::SkipWithWarning,
        ..ImportOptions::default()
    };
    let draft = import_svg(svg, &lenient).unwrap();
    let warn = draft
        .diagnostics
        .iter()
        .find(|d| d.code == Code::UnknownGroup)
        .unwrap();
    assert_eq!(warn.severity, Severity::Warning);
    assert!(draft
        .rig
        .parts
        .iter()
        .all(|p| p.id == "head" || p.id == "body"));
}

#[test]
fn ungrouped_shape_is_reported() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="5" height="5"/>
        <g id="head"><rect x="10" y="0" width="40" height="30"/></g>
        <g id="body"><rect x="10" y="30" width="40" height="60"/></g></svg>"#;
    assert_eq!(codes(&rejected(svg)), [Code::UngroupedShape]);
}

#[test]
fn external_references_are_rejected_without_network() {
    let list = rejected(include_bytes!("fixtures/external_href.svg"));
    assert!(codes(&list).contains(&Code::ExternalReference));
    let css = br#"<svg xmlns="http://www.w3.org/2000/svg"><g id="head"><rect width="9" height="9" style="fill:url(http://x.test/a.svg#p)"/></g></svg>"#;
    assert!(codes(&rejected(css)).contains(&Code::ExternalReference));
}

#[test]
fn non_finite_geometry_is_rejected() {
    let list = rejected(include_bytes!("fixtures/non_finite.svg"));
    assert!(codes(&list).contains(&Code::NonFiniteGeometry));
    let huge = br#"<svg xmlns="http://www.w3.org/2000/svg"><g id="head"><path d="M0 0 L1e999 0 L5 5 Z"/></g>
        <g id="body"><rect width="9" height="9"/></g></svg>"#;
    assert!(!codes(&rejected(huge)).is_empty());
}

#[test]
fn oversized_files_are_rejected_before_parsing() {
    let mut data = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><!--".to_vec();
    data.extend(std::iter::repeat_n(b'x', 3_000_000));
    data.extend(b"--></svg>");
    match import_svg(&data, &ImportOptions::default()) {
        Err(ImportError::TooLarge { bytes, max }) => {
            assert!(bytes > max);
            assert!(ImportError::TooLarge { bytes, max }
                .to_string()
                .contains("liian suuri"));
        }
        other => panic!("{other:?}"),
    }
    let path = std::env::temp_dir().join(format!("koeta-huge-{}.svg", std::process::id()));
    std::fs::write(&path, &data).unwrap();
    let result = import_svg_file(&path, &ImportOptions::default());
    std::fs::remove_file(&path).ok();
    assert!(matches!(result, Err(ImportError::TooLarge { .. })));
}

#[test]
fn unsupported_content_is_warned_about() {
    let draft = import_svg(
        include_bytes!("fixtures/data_image_and_text.svg"),
        &ImportOptions::default(),
    )
    .unwrap();
    assert!(draft
        .diagnostics
        .iter()
        .any(|d| d.code == Code::UnsupportedElement && d.message.contains("Teksti")));
    // No arms or legs: four warnings, and the draft still works.
    assert_eq!(
        draft
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::MissingLimb)
            .count(),
        4
    );
    let script = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script>
        <g id="head"><rect width="9" height="9"/></g><g id="body"><rect width="9" height="9"/></g></svg>"#;
    assert!(codes(&rejected(script)).contains(&Code::UnsupportedElement));
}

#[test]
fn mouth_shapes_need_a_base_and_a_single_path() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg">
        <g id="head"><rect x="0" y="0" width="40" height="30"/>
          <g id="mouth"><g id="a"><rect x="5" y="20" width="10" height="5"/></g></g></g>
        <g id="body"><rect x="0" y="30" width="40" height="60"/></g></svg>"#;
    assert!(codes(&rejected(svg)).contains(&Code::MissingMouth));
    let two = br#"<svg xmlns="http://www.w3.org/2000/svg">
        <g id="head"><rect x="0" y="0" width="40" height="30"/>
          <g id="mouth"><rect x="5" y="20" width="10" height="5"/>
          <g id="a"><rect x="5" y="20" width="10" height="5"/><rect x="5" y="21" width="9" height="2"/></g></g></g>
        <g id="body"><rect x="0" y="30" width="40" height="60"/></g></svg>"#;
    assert!(codes(&rejected(two)).contains(&Code::MultipleMouthShapes));
}

#[test]
fn bad_input_files_get_typed_errors() {
    assert!(matches!(
        import_svg(b"<svg", &ImportOptions::default()),
        Err(ImportError::Xml(_))
    ));
    assert!(matches!(
        import_svg(b"<html/>", &ImportOptions::default()),
        Err(ImportError::NotSvg)
    ));
    assert!(matches!(
        import_svg(&[0xff, 0xfe], &ImportOptions::default()),
        Err(ImportError::NotUtf8)
    ));
    let bad_id = ImportOptions {
        id: "kaksi sanaa".into(),
        ..ImportOptions::default()
    };
    assert!(matches!(
        import_svg(VALID, &bad_id),
        Err(ImportError::InvalidId(_))
    ));
    // An entity declaration must not be expanded.
    let dtd = br#"<!DOCTYPE svg [<!ENTITY a "x">]><svg xmlns="http://www.w3.org/2000/svg"/>"#;
    assert!(matches!(
        import_svg(dtd, &ImportOptions::default()),
        Err(ImportError::Xml(_))
    ));
}

#[test]
fn naming_rules_cover_finnish_and_english() {
    use naming::{classify, LimbKind, Role, Side, Simple};
    let c = |n: &str| classify(n, None);
    assert_eq!(c("Pää"), Some(Role::Simple(Simple::Head)));
    assert_eq!(c("vartalo"), Some(Role::Simple(Simple::Body)));
    assert_eq!(c("Hiukset"), Some(Role::Simple(Simple::Hair)));
    assert_eq!(c("arm-L"), Some(Role::Limb(LimbKind::Arm, Side::Left)));
    assert_eq!(
        c("jalka oikea"),
        Some(Role::Limb(LimbKind::Leg, Side::Right))
    );
    assert_eq!(c("vasen_silmä"), Some(Role::Eye(Side::Left)));
    assert_eq!(c("mouth/kiinni"), Some(Role::MouthShape("closed")));
    assert_eq!(c("suu/A"), Some(Role::MouthShape("a")));
    assert_eq!(c("mouth_fv"), Some(Role::MouthShape("teeth_lip")));
    assert_eq!(c("g1234"), Some(Role::Transparent));
    assert_eq!(c("Layer 1"), Some(Role::Transparent));
    assert_eq!(c("hännän_koriste"), None);
    assert_eq!(c("mouth/xyz"), None);
}
