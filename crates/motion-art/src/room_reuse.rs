//! Reuse of a dressed room in another scene or episode.
//!
//! A scene's room is its artwork that belongs to no character and no moment:
//! layers that are neither attached to an actor or bone nor time-limited, and
//! the lights that are likewise permanent. Time-of-day lights are not part of
//! it, so the receiving scene keeps its own time, and changing the time never
//! moves a layer. Coordinates are copied unchanged.
use crate::time_of_day::preset_time;
use crate::{ArtUnit, Command, Document, Error, Layer, Light, LightSource};
use std::collections::{BTreeMap, BTreeSet};

/// Scene id of the artwork returned by [`take_room`].
pub const ROOM_SCENE: &str = "huone";

#[derive(Debug, thiserror::Error)]
pub enum RoomError {
    #[error("the room has no artwork")]
    Empty,
    #[error("grouped artwork cannot be reused as a room")]
    Grouped,
    #[error("artwork that uses project images cannot be reused as a room")]
    Images,
    #[error(transparent)]
    Art(#[from] Error),
}

fn room_layer(layer: &Layer, scene_id: &str) -> bool {
    layer.scene_id == scene_id
        && layer.attachment.is_none()
        && layer.bone.is_none()
        && layer.active.is_none()
}

/// `layers` are the ids of the room's own layers; a screen glow must follow one.
fn room_light(light: &Light, scene_id: &str, layers: &BTreeSet<&str>) -> bool {
    if light.scene_id != scene_id || light.active.is_some() || preset_time(light).is_some() {
        return false;
    }
    match &light.source {
        LightSource::Radial {
            attachment,
            track,
            screen_glow,
            ..
        } => {
            attachment.is_none()
                && track.is_empty()
                && screen_glow
                    .as_ref()
                    .is_none_or(|g| layers.contains(g.layer_id.as_str()))
        }
        _ => true,
    }
}

/// `light` in scene `to`. Panels own lights by an `<owner>/<scene>/` id prefix,
/// so that part of the id follows the scene.
fn moved_light(light: &Light, from: &str, to: &str) -> Light {
    let mut parts: Vec<&str> = light.id.split('/').collect();
    if parts.len() > 2 && parts[1] == from {
        parts[1] = to;
    }
    Light {
        id: parts.join("/"),
        scene_id: to.into(),
        ..light.clone()
    }
}

/// The room of `scene_id` as its own artwork with scene id [`ROOM_SCENE`], and
/// the number of the scene's layers left behind (attached or time-limited).
pub fn take_room(document: &Document, scene_id: &str) -> Result<(Document, usize), RoomError> {
    if document.groups.iter().any(|g| g.scene_id == scene_id) {
        return Err(RoomError::Grouped);
    }
    // Sibling order, not list order, decides what is drawn on top.
    let mut ordered: Vec<&Layer> = document.layers.iter().collect();
    if !document.order.is_empty() {
        ordered.sort_by_key(|l| {
            document
                .order
                .iter()
                .position(|u| matches!(u, ArtUnit::Layer(id) if id == &l.id))
        });
    }
    let mut room = Document::default();
    let mut left_out = 0;
    for layer in ordered.into_iter().filter(|l| l.scene_id == scene_id) {
        if !room_layer(layer, scene_id) {
            left_out += 1;
            continue;
        }
        if layer.image_assets().next().is_some() {
            return Err(RoomError::Images);
        }
        room.layers.push(Layer {
            scene_id: ROOM_SCENE.into(),
            ..layer.clone()
        });
    }
    let ids: BTreeSet<&str> = room.layers.iter().map(|l| l.id.as_str()).collect();
    let lights: Vec<Light> = document
        .lights
        .iter()
        .filter(|l| room_light(l, scene_id, &ids))
        .map(|l| moved_light(l, scene_id, ROOM_SCENE))
        .collect();
    room.lights = lights;
    if room.layers.is_empty() && room.lights.is_empty() {
        return Err(RoomError::Empty);
    }
    room.validate()?;
    Ok((room, left_out))
}

/// `<prefix><number>` at the start of an id such as `dress3_0` or `bgb2_far_1`.
fn unit_number<'a>(id: &'a str, prefix: &str) -> Option<(u64, &'a str)> {
    let rest = id.strip_prefix(prefix)?;
    let (number, tail) = rest.split_once('_')?;
    Some((number.parse().ok()?, tail))
}

/// Give a copied layer an id that is free in the receiving document. Set
/// dressing (`dress<N>_`) and built backgrounds (`bgb<N>_`) keep their shape,
/// so both stay editable and the background keeps its parallax.
fn free_id(
    id: &str,
    taken: &BTreeSet<String>,
    units: &BTreeMap<(&'static str, u64), u64>,
) -> String {
    for prefix in ["dress", "bgb"] {
        let Some((old, tail)) = unit_number(id, prefix) else {
            continue;
        };
        if let Some(new) = units.get(&(prefix, old)) {
            return format!("{prefix}{new}_{tail}");
        }
    }
    let mut candidate = id.to_owned();
    let mut n = 1;
    while taken.contains(&candidate) {
        n += 1;
        candidate = format!("{id}-{n}");
    }
    candidate
}

/// `target` with the room of `scene_id` replaced by `room` (from [`take_room`]),
/// and the number of layers replaced. Characters' and timed artwork and the
/// scene's time of day stay. Coordinates are not changed.
pub fn put_room(
    target: &Document,
    scene_id: &str,
    room: &Document,
) -> Result<(Document, usize), RoomError> {
    let (room, _) = take_room(room, ROOM_SCENE)?;
    let old: BTreeSet<String> = target
        .layers
        .iter()
        .filter(|l| room_layer(l, scene_id))
        .map(|l| l.id.clone())
        .collect();
    let old_ids: BTreeSet<&str> = old.iter().map(String::as_str).collect();
    let mut next = target.clone();
    next.lights.retain(|l| !room_light(l, scene_id, &old_ids));
    for id in &old {
        next.apply(Command::Remove { id: id.clone() })?;
    }

    // Unit numbers are unique across the document: continue after the highest.
    let mut units: BTreeMap<(&'static str, u64), u64> = BTreeMap::new();
    for prefix in ["dress", "bgb"] {
        let highest = next
            .layers
            .iter()
            .filter_map(|l| unit_number(&l.id, prefix))
            .map(|(n, _)| n)
            .max()
            .unwrap_or(0);
        let copied: BTreeSet<u64> = room
            .layers
            .iter()
            .filter_map(|l| unit_number(&l.id, prefix))
            .map(|(n, _)| n)
            .collect();
        for (index, old) in copied.into_iter().enumerate() {
            units.insert((prefix, old), highest + 1 + index as u64);
        }
    }
    let mut taken: BTreeSet<String> = next
        .layers
        .iter()
        .map(|l| l.id.clone())
        .chain(next.groups.iter().map(|g| g.id.clone()))
        .collect();
    let mut renamed = BTreeMap::new();
    let layers: Vec<Layer> = room
        .layers
        .iter()
        .map(|layer| {
            let id = free_id(&layer.id, &taken, &units);
            taken.insert(id.clone());
            renamed.insert(layer.id.clone(), id.clone());
            Layer {
                id,
                scene_id: scene_id.into(),
                ..layer.clone()
            }
        })
        .collect();
    // Below the scene's remaining artwork, so attached items stay on top.
    if !next.order.is_empty() || !next.groups.is_empty() {
        next.order
            .splice(0..0, layers.iter().map(|l| ArtUnit::Layer(l.id.clone())));
    }
    next.layers.splice(0..0, layers);

    let mut light_ids: BTreeSet<String> = next.lights.iter().map(|l| l.id.clone()).collect();
    for light in &room.lights {
        let mut light = moved_light(light, ROOM_SCENE, scene_id);
        let base = light.id.clone();
        let mut n = 1;
        while !light_ids.insert(light.id.clone()) {
            n += 1;
            light.id = format!("{base}-{n}");
        }
        if let LightSource::Radial {
            screen_glow: Some(glow),
            ..
        } = &mut light.source
        {
            if let Some(id) = renamed.get(&glow.layer_id) {
                glow.layer_id = id.clone();
            }
        }
        next.lights.push(light);
    }
    next.validate()?;
    Ok((next, old.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Color, Point, TimeOfDay};

    #[test]
    fn room_lamps_follow_the_room_and_sibling_order_is_kept() {
        let mut source =
            crate::with_time_of_day(&Document::default(), "a", TimeOfDay::Evening).unwrap();
        for (id, x) in [("yksi", 1.0), ("kaksi", 2.0)] {
            let layer = serde_json::from_value(serde_json::json!({
                "id": id, "scene_id": "a", "name": id, "visible": true, "opacity": 1.0,
                "attachment": null, "clip": null,
                "content": {"type": "rectangle",
                    "rect": {"x": x, "y": 0.0, "width": 5.0, "height": 5.0},
                    "color": {"r": 1, "g": 2, "b": 3, "a": 255}}
            }))
            .unwrap();
            source.apply(Command::Add(layer)).unwrap();
        }
        // The second layer of the list is drawn first.
        source.order = vec![
            ArtUnit::Layer("kaksi".into()),
            ArtUnit::Layer("yksi".into()),
        ];
        source.lights.push(Light {
            id: "world/a/lamppu".into(),
            scene_id: "a".into(),
            visible: true,
            active: None,
            flicker: None,
            behind_actors: true,
            source: LightSource::Radial {
                position: Point { x: 3.0, y: 4.0 },
                radius: 50.0,
                aspect: 1.0,
                softness: 1.0,
                color: Color {
                    r: 255,
                    g: 200,
                    b: 100,
                    a: 255,
                },
                intensity: 0.5,
                blend: crate::BlendMode::Screen,
                attachment: None,
                track: Vec::new(),
                screen_glow: None,
            },
        });
        let (room, left_out) = take_room(&source, "a").unwrap();
        assert_eq!(left_out, 0);
        assert_eq!(room.lights.len(), 1);
        assert_eq!(room.lights[0].id, "world/huone/lamppu");
        let ids: Vec<_> = room.layers.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids, ["kaksi", "yksi"]);

        // Into the same document: new ids, the lamp keyed to the new scene.
        let (next, replaced) = put_room(&source, "b", &room).unwrap();
        assert_eq!(replaced, 0);
        assert!(next.lights.iter().any(|l| l.id == "world/b/lamppu"));
        let drawn: Vec<_> = next
            .composition("b", crate::Plane::Foreground, 0.0, None)
            .unwrap()
            .into_iter()
            .map(|step| match step {
                crate::CompositionStep::Layer(l) => l.id.clone(),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(drawn, ["kaksi-2", "yksi-2"]);
        // Replacing again does not pile up lamps or layers.
        let (again, replaced) = put_room(&next, "b", &room).unwrap();
        assert_eq!(replaced, 2);
        assert_eq!(again.layers.len(), next.layers.len());
        assert_eq!(again.lights.len(), next.lights.len());
    }
}
