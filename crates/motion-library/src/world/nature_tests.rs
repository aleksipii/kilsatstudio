use super::flora::*;
use super::terrain::*;
use super::water::*;
use super::wear::*;
use motion_art::{Color, Point, Rect};

fn ridge() -> RidgeSpec {
    RidgeSpec {
        seed: 7,
        width: 1920.0,
        height: 1080.0,
        horizon_y: 500.0,
        amplitude: 200.0,
        roughness: 0.5,
        octaves: 4,
        samples: 128,
        haze: Color {
            r: 180,
            g: 200,
            b: 230,
            a: 255,
        },
    }
}
fn area() -> Rect {
    Rect {
        x: 0.0,
        y: 600.0,
        width: 800.0,
        height: 400.0,
    }
}
fn on_grid(v: f64) -> bool {
    (v * 64.0).fract() == 0.0
}

#[test]
fn ridges_deterministic_bounded_quantized() {
    let a = ridge_bands(&ridge()).unwrap();
    assert_eq!(a, ridge_bands(&ridge()).unwrap());
    let mut other = ridge();
    other.seed = 8;
    assert_ne!(a, ridge_bands(&other).unwrap());
    assert_eq!(a.len(), 3);
    assert!(a[0].atmosphere.strength > a[2].atmosphere.strength);
    assert!(a[0].parallax < a[2].parallax);
    for b in &a {
        assert_eq!(b.points.len(), 128);
        assert!(b
            .points
            .iter()
            .all(|p| (0.0..=1080.0).contains(&p.y) && on_grid(p.x) && on_grid(p.y)));
        assert!(b.points.windows(2).all(|w| w[0].x <= w[1].x));
        assert_eq!(b.polygon(1080.0).len(), 130);
    }
}

#[test]
fn ridge_errors() {
    let mut s = ridge();
    s.samples = 5000;
    assert!(matches!(ridge_bands(&s), Err(NatureError::TooMany { .. })));
    s = ridge();
    s.roughness = f64::NAN;
    assert!(ridge_bands(&s).is_err());
    s = ridge();
    s.octaves = 0;
    assert!(ridge_bands(&s).is_err());
    s = ridge();
    s.horizon_y = 2000.0;
    assert!(ridge_bands(&s).is_err());
}

#[test]
fn poisson_min_distance_bounds_and_determinism() {
    let ex = [Rect {
        x: 100.0,
        y: 700.0,
        width: 200.0,
        height: 100.0,
    }];
    let pts = poisson_disk(3, &area(), 24.0, 5000, &ex).unwrap();
    assert!(pts.len() > 100);
    assert_eq!(pts, poisson_disk(3, &area(), 24.0, 5000, &ex).unwrap());
    for (i, p) in pts.iter().enumerate() {
        assert!(p.x >= 0.0 && p.x <= 800.0 && p.y >= 600.0 && p.y <= 1000.0);
        assert!(!(p.x >= 100.0 && p.x <= 300.0 && p.y >= 700.0 && p.y <= 800.0));
        for q in &pts[i + 1..] {
            assert!((p.x - q.x).hypot(p.y - q.y) >= 24.0, "{p:?} {q:?}");
        }
    }
    assert_eq!(poisson_disk(3, &area(), 24.0, 10, &ex).unwrap().len(), 10);
}

#[test]
fn poisson_and_flora_errors() {
    assert!(poisson_disk(1, &area(), 0.0, 10, &[]).is_err());
    assert!(poisson_disk(1, &area(), f64::NAN, 10, &[]).is_err());
    assert!(matches!(
        poisson_disk(1, &area(), 5.0, MAX_FLORA + 1, &[]),
        Err(NatureError::TooMany { .. })
    ));
    let mut spec = FloraSpec {
        seed: 1,
        area: area(),
        min_distance: 30.0,
        max_plants: 100,
        species: vec![],
        exclude: vec![],
    };
    assert!(matches!(
        scatter_flora(&spec),
        Err(NatureError::Empty { .. })
    ));
    spec.species = vec![("pine".into(), 3.0), ("birch".into(), 1.0)];
    let a = scatter_flora(&spec).unwrap();
    assert_eq!(a, scatter_flora(&spec).unwrap());
    assert!(a.iter().all(|p| (0.75..=1.25).contains(&p.scale)));
    assert!(a.iter().any(|p| p.species == "pine"));
    spec.species[0].1 = -1.0;
    assert!(scatter_flora(&spec).is_err());
}

#[test]
fn water_bands_cover_surface_and_reflection_stays_below() {
    let s = Rect {
        x: 0.0,
        y: 700.0,
        width: 1000.0,
        height: 300.0,
    };
    let b = water_bands(&s, 4).unwrap();
    assert_eq!(b.len(), 4);
    assert_eq!(b[0].rect.y, 700.0);
    let last = b[3].rect;
    assert_eq!(last.y + last.height, 1000.0);
    assert!(b
        .windows(2)
        .all(|w| w[0].parallax < w[1].parallax && w[0].rect.y + w[0].rect.height == w[1].rect.y));
    assert!(water_bands(&s, 0).is_err());
    assert!(water_bands(&s, 99).is_err());
    let ridge = ridge_bands(&ridge()).unwrap();
    let r = reflect_profile(1, &ridge[0].points, 700.0, 1000.0, 3.0).unwrap();
    assert_eq!(
        r,
        reflect_profile(1, &ridge[0].points, 700.0, 1000.0, 3.0).unwrap()
    );
    assert_eq!(r.len(), ridge[0].points.len());
    assert!(r.iter().all(|p| (700.0..=1000.0).contains(&p.y)));
    assert!(reflect_profile(1, &[], 700.0, 1000.0, 3.0).is_err());
    assert!(reflect_profile(
        1,
        &[Point {
            x: f64::NAN,
            y: 0.0
        }],
        700.0,
        1000.0,
        3.0
    )
    .is_err());
}

#[test]
fn age_fades_palette_and_adds_stains() {
    let pal = [Color {
        r: 200,
        g: 40,
        b: 40,
        a: 255,
    }];
    let new = age_palette(&pal, Age::new(0.0).unwrap()).unwrap();
    assert_eq!(new[0], pal[0]);
    let old = age_palette(&pal, Age::new(1.0).unwrap()).unwrap();
    assert!(old[0].r < 200 && old[0].g > 40 && old[0].a == 255);
    assert!(Age::new(1.5).is_err() && Age::new(f64::NAN).is_err());
    let a = area();
    assert!(stains(1, &a, Age::new(0.0).unwrap(), 20)
        .unwrap()
        .is_empty());
    let s = stains(1, &a, Age::new(1.0).unwrap(), 20).unwrap();
    assert_eq!(s.len(), 20);
    assert_eq!(s, stains(1, &a, Age::new(1.0).unwrap(), 20).unwrap());
    for x in &s {
        assert!(x.rect.x >= a.x && x.rect.x + x.rect.width <= a.x + a.width);
        assert!(x.rect.y >= a.y && x.rect.y + x.rect.height <= a.y + a.height);
        assert!(x.opacity <= 0.5);
    }
    assert!(stains(1, &a, Age::new(1.0).unwrap(), MAX_STAINS + 1).is_err());
}

#[test]
fn facade_layer_structure() {
    let a = Rect {
        x: 0.0,
        y: 0.0,
        width: 300.0,
        height: 400.0,
    };
    let wall = Color {
        r: 180,
        g: 160,
        b: 140,
        a: 255,
    };
    let l = facade_layers(2, &a, 4, 3, wall, Age::new(0.8).unwrap()).unwrap();
    assert_eq!(
        l,
        facade_layers(2, &a, 4, 3, wall, Age::new(0.8).unwrap()).unwrap()
    );
    assert_eq!(l[0].kind, FacadeLayerKind::Wall);
    assert_eq!(
        l.iter()
            .filter(|x| x.kind == FacadeLayerKind::Window)
            .count(),
        12
    );
    assert!(l.windows(2).all(|w| w[0].kind <= w[1].kind));
    assert!(facade_layers(2, &a, 0, 3, wall, Age::new(0.0).unwrap()).is_err());
    assert!(facade_layers(2, &a, 65, 3, wall, Age::new(0.0).unwrap()).is_err());
}

fn streets(seed: u64, extra: f64) -> StreetSpec {
    StreetSpec {
        seed,
        area: Rect {
            x: 0.0,
            y: 0.0,
            width: 900.0,
            height: 600.0,
        },
        cols: 6,
        rows: 5,
        jitter: 0.3,
        extra_edges: extra,
    }
}

#[test]
fn street_graph_connected_deterministic() {
    for seed in 0..20 {
        let g = street_graph(&streets(seed, 0.0)).unwrap();
        assert_eq!(g.nodes.len(), 30);
        assert!(g.is_connected());
        assert_eq!(g.edges.len(), 29, "pure spanning tree");
        let more = street_graph(&streets(seed, 0.5)).unwrap();
        assert!(more.is_connected() && more.edges.len() >= 29);
        assert!(more.edges.windows(2).all(|w| w[0] < w[1]) && more.edges.iter().all(|e| e.0 < e.1));
        assert!(more
            .nodes
            .iter()
            .all(|p| (0.0..=900.0).contains(&p.x) && (0.0..=600.0).contains(&p.y) && on_grid(p.x)));
    }
    assert_eq!(
        street_graph(&streets(5, 0.3)).unwrap(),
        street_graph(&streets(5, 0.3)).unwrap()
    );
    assert_ne!(
        street_graph(&streets(5, 0.3)).unwrap(),
        street_graph(&streets(6, 0.3)).unwrap()
    );
}

#[test]
fn street_graph_errors() {
    let mut s = streets(1, 0.1);
    s.cols = 1;
    assert!(street_graph(&s).is_err());
    s.cols = 33;
    assert!(matches!(street_graph(&s), Err(NatureError::TooMany { .. })));
    s = streets(1, 2.0);
    assert!(street_graph(&s).is_err());
    s = streets(1, 0.1);
    s.area.width = 0.0;
    assert!(street_graph(&s).is_err());
}
