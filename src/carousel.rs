//! Home's app carousel: the focused app in front, every other app dimmed behind it on
//! both sides. Cards stay flat because partial redraw and occlusion use untilted rects.
use crate::state::{HOME_TILE_HEIGHT, HOME_TILE_WIDTH, Rect};

pub const FRONT_WIDTH: f32 = 560.;
pub const FRONT_HEIGHT: f32 = FRONT_WIDTH * HOME_TILE_HEIGHT / HOME_TILE_WIDTH;
pub const MID: f32 = 730.;
/// Below this count the row has ends; otherwise it wraps, so both sides stay populated.
const WRAP_FROM: usize = 8;
const REACH: f32 = 3.5;

pub struct Card {
    pub index: usize,
    pub rect: Rect,
    /// The part not hidden by the next card towards the front.
    pub visible: Rect,
    pub alpha: f32,
    pub brightness: f32,
}

fn ramp(depth: f32, stops: [f32; 4]) -> f32 {
    let depth = depth.clamp(0., 3.);
    let step = (depth as usize).min(2);
    stops[step] + (stops[step + 1] - stops[step]) * (depth - step as f32)
}

fn width(depth: f32) -> f32 {
    FRONT_WIDTH * ramp(depth, [1., 0.78, 0.62, 0.5])
}

fn travel(depth: f32) -> f32 {
    ramp(depth, [0., 400., 668., 883.]) + 180. * (depth - 3.).max(0.)
}

fn outer_edge(depth: f32) -> f32 {
    travel(depth) + width(depth) / 2.
}

/// The signed distance of a card from the front, by the shorter way around.
pub fn offset(index: usize, position: f32, count: usize) -> f32 {
    let offset = index as f32 - position;
    if count < WRAP_FROM {
        return offset;
    }
    let count = count as f32;
    (offset + count / 2.).rem_euclid(count) - count / 2.
}

pub fn step(index: usize, forward: bool, count: usize) -> usize {
    match (forward, count < WRAP_FROM) {
        _ if count == 0 => 0,
        (true, true) => (index + 1).min(count - 1),
        (false, true) => index.saturating_sub(1),
        (true, false) => (index + 1) % count,
        (false, false) => (index + count - 1) % count,
    }
}

/// Moves `position` towards `index`; returns the new position.
pub fn advance(position: f32, index: usize, count: usize, dt: f32) -> f32 {
    let distance = offset(index, position, count);
    if distance.abs() < 0.004 {
        return index as f32;
    }
    let next = position + distance * (1. - (-13. * dt).exp());
    if count < WRAP_FROM {
        next
    } else {
        next.rem_euclid(count as f32)
    }
}

/// Visible cards, back to front.
pub fn cards(count: usize, position: f32) -> Vec<Card> {
    let mut cards: Vec<_> = (0..count)
        .filter_map(|index| {
            let offset = offset(index, position, count);
            let depth = offset.abs();
            if depth >= REACH {
                return None;
            }
            let side = if offset < 0. { -1. } else { 1. };
            let (w, h) = (width(depth), width(depth) * FRONT_HEIGHT / FRONT_WIDTH);
            let rect = Rect::new(960. + side * travel(depth) - w / 2., MID - h / 2., w, h);
            let hidden = if depth >= 1. {
                outer_edge(depth - 1.) - (travel(depth) - w / 2.)
            } else {
                depth * (outer_edge(0.) - (travel(1.) - width(1.) / 2.))
            }
            .max(0.);
            let visible = Rect::new(
                if side > 0. { rect.x + hidden } else { rect.x },
                rect.y,
                rect.w - hidden,
                rect.h,
            );
            Some((
                depth,
                Card {
                    index,
                    rect,
                    visible,
                    alpha: ((REACH - depth) / 0.5).min(1.),
                    brightness: ramp(depth, [1., 0.5, 0.32, 0.2]),
                },
            ))
        })
        .collect();
    cards.sort_by(|a, b| b.0.total_cmp(&a.0));
    cards.into_iter().map(|(_, card)| card).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_row_wraps_and_fills_both_sides() {
        let cards = cards(33, 0.);
        assert_eq!(cards.len(), 7);
        let front = cards.last().unwrap();
        assert_eq!((front.index, front.brightness), (0, 1.));
        assert_eq!(front.rect.center().0, 960.);
        let mut order: Vec<_> = cards.iter().map(|c| (c.rect.x as i32, c.index)).collect();
        order.sort();
        let order: Vec<_> = order.into_iter().map(|c| c.1).collect();
        assert_eq!(order, [30, 31, 32, 0, 1, 2, 3]);
        assert!(cards.iter().all(|c| c.index == 0 || c.brightness <= 0.5));
        assert!(cards.iter().all(|c| c.visible.w > 0. && c.alpha == 1.));
    }

    #[test]
    fn a_short_row_has_ends() {
        assert_eq!(step(0, false, 4), 0);
        assert_eq!(step(3, true, 4), 3);
        assert_eq!(step(0, false, 33), 32);
        assert_eq!(step(32, true, 33), 0);
        assert!(cards(0, 0.).is_empty());
        assert_eq!(cards(1, 0.).len(), 1);
        assert_eq!(cards(4, 0.).len(), 4);
    }

    #[test]
    fn motion_takes_the_short_way_around_and_settles() {
        let mut position = 0.;
        position = advance(position, 32, 33, 1. / 60.);
        assert!(position > 32. && position < 33.);
        for _ in 0..60 {
            position = advance(position, 32, 33, 1. / 60.);
        }
        assert_eq!(position, 32.);
    }
}
