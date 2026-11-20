//! Spawn character tokens on a firing map with bounded placement attempts.
use super::super::Firing;
use crate::rng::entity_id as fresh_id;
use crate::{GameRng, GameState};
use dnd_protocol::{
    CharacterId, Event, MapId, SpawnPlacement, TokenDto, TokenId, TokenLayer, Version, ZoneShape,
};

/// Tokens of `character` appear on the firing map; nothing spawns without a map context.
pub(super) fn spawn_tokens(
    work: &GameState,
    character: CharacterId,
    count: u8,
    placement: SpawnPlacement,
    firing: &Firing,
    rng: &mut dyn GameRng,
) -> Vec<Event> {
    let Some(map_id) = firing.map_id else {
        return Vec::new();
    };
    let Some(who) = work.characters.get(&character) else {
        return Vec::new();
    };
    let mut events = Vec::new();
    for n in 0..count {
        let Some((x, y)) = spawn_point(work, map_id, placement, n, rng) else {
            break;
        };
        events.push(Event::TokenCreated {
            token: TokenDto {
                id: TokenId(fresh_id(rng)),
                map_id,
                character_id: Some(character),
                asset_id: None,
                name: who.name.clone(),
                x,
                y,
                rotation: 0.0,
                scale: 1.0,
                layer: TokenLayer::Tokens,
                disposition: dnd_protocol::TokenDisposition::Neutral,
                visible: true,
                inspector: None,
                version: Version::INITIAL,
            },
        });
    }
    events
}

/// Where the `n`-th spawned token lands: a fanned-out point, or a random spot inside the zone.
fn spawn_point(
    state: &GameState,
    map_id: MapId,
    placement: SpawnPlacement,
    n: u8,
    rng: &mut dyn GameRng,
) -> Option<(i64, i64)> {
    let map = state.maps.get(&map_id)?;
    let point = match placement {
        SpawnPlacement::Point { x, y } => {
            let step = (map.grid.cell_size * 16.0).max(16.0) as i64;
            let (col, row) = (i64::from(n) % 5, i64::from(n) / 5);
            (x + col * step, y + row * step)
        }
        SpawnPlacement::Zone { id } => {
            let zone = state.zones.get(&id).filter(|z| z.map_id == map_id)?;
            let (min_x, min_y, max_x, max_y) = shape_bounds(&zone.shape)?;
            let mut found = None;
            for _ in 0..32 {
                let span_x = u64::try_from(max_x - min_x).unwrap_or(0).max(1);
                let span_y = u64::try_from(max_y - min_y).unwrap_or(0).max(1);
                let px = min_x + i64::try_from(rng.next_u64() % span_x).unwrap_or(0);
                let py = min_y + i64::try_from(rng.next_u64() % span_y).unwrap_or(0);
                if zone.shape.contains(px, py) {
                    found = Some((px, py));
                    break;
                }
            }
            found.unwrap_or(((min_x + max_x) / 2, (min_y + max_y) / 2))
        }
    };
    Some((
        point.0.clamp(0, map.width * 16),
        point.1.clamp(0, map.height * 16),
    ))
}

/// The bounding box of every part of a zone shape, in Units16.
fn shape_bounds(shape: &ZoneShape) -> Option<(i64, i64, i64, i64)> {
    let mut bounds: Option<(i64, i64, i64, i64)> = None;
    for part in shape.parts() {
        let part_bounds = match &part {
            ZoneShape::Rect {
                x,
                y,
                width,
                height,
            } => (*x, *y, x.saturating_add(*width), y.saturating_add(*height)),
            ZoneShape::Polygon { points } => {
                let xs = points.as_chunks::<2>().0.iter().map(|[x, _]| *x);
                let ys = points.as_chunks::<2>().0.iter().map(|[_, y]| *y);
                match (xs.clone().min(), ys.clone().min(), xs.max(), ys.max()) {
                    (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
                    _ => continue,
                }
            }
            ZoneShape::Union { .. } => continue,
        };
        bounds = Some(match bounds {
            None => part_bounds,
            Some((a, b, c, d)) => (
                a.min(part_bounds.0),
                b.min(part_bounds.1),
                c.max(part_bounds.2),
                d.max(part_bounds.3),
            ),
        });
    }
    bounds
}
