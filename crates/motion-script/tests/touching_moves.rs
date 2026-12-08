//! Moves that only touch must not be rejected because of float rounding.

#[test]
fn frame_aligned_back_to_back_moves_are_accepted() {
    let source = |first: f64, length: f64, second: f64| {
        format!(
            "project: {{title: T, fps: 24, width: 640, height: 360}}\n\
             characters: {{A: {{asset: a}}}}\nscenes:\n- id: s\n  duration: 2\n  events:\n\
             \x20 - {{type: move, at: {first}, duration: {length}, actor: A, x: 1, y: 1}}\n\
             \x20 - {{type: move, at: {second}, duration: 0.5, actor: A, x: 2, y: 1}}\n"
        )
    };
    motion_script::parse(&source(0.1, 0.2, 0.3)).unwrap();
    for start in 0..12 {
        for length in 1..12 {
            let (a, d) = (start as f64 / 24.0, length as f64 / 24.0);
            motion_script::parse(&source(a, d, (start + length) as f64 / 24.0)).unwrap();
        }
    }
    assert!(motion_script::parse(&source(0.1, 0.2, 0.25)).is_err());
}
