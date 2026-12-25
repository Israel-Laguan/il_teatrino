//! Fit the gestures to the skin of a hand: fingers stop at the palm, and thumbs lie on fingers.
use super::*;
use crate::gesture::{Contact, Gesture};
use crate::{Part, Solid};
use std::collections::HashMap;

/// Cells of the height map over the palm, in metres.
const CELL: f32 = 0.004;

impl Skin {
    /// The gesture as degrees from a straight digit, like `Gesture::bends`.
    pub fn gesture(&self, gesture: Gesture) -> [Bends; 5] {
        let mut out = gesture.bends();
        let size = self.hand.size();
        let solid = |solid| Shape::new(vec![Part { solid, at: Vec3::ZERO, turn: Quat::IDENTITY }]).expect("has a size");
        let held = match gesture.contact() {
            Contact::Free => return out,
            Contact::Bar(radius) => {
                let half = Vec3::new(radius * size, radius * size, 2. * size);
                self.hold(half, &solid(Solid::Cylinder { radius: half.x, half: half.z })).map(|found| found.1)
            }
            Contact::Fold(fingers, over) => {
                let palm = self.heights();
                for &d in fingers {
                    out[d] = self.fold(d, out[d], &palm);
                }
                if !over.is_empty() {
                    let middle = |d: &usize| self.segments(*d, out[*d])[1].at;
                    // The backs of the middle segments face out of the palm.
                    let top = over.iter().map(middle).sum::<Vec3>() / over.len() as f32;
                    let parts = fingers.iter().flat_map(|d| self.segments(*d, out[*d])).collect();
                    out[THUMB] = self.thumb_on(&Shape::new(parts).expect("fingers have a size"), out[THUMB], Some(top));
                }
                return out;
            }
            Contact::Meet(fingers, thick) => {
                let radius = thick * size / 2.;
                let shape = if radius > 0. {
                    // Around the middle between the fingertips, on the side of their pads.
                    let pads: Vec<_> = fingers.iter().map(|d| self.pad(*d, out[*d])).collect();
                    let mean = |pick: &dyn Fn(&(Vec3, Vec3)) -> Vec3| pads.iter().map(pick).sum::<Vec3>() / pads.len() as f32;
                    let at = mean(&|p| p.0) + mean(&|p| p.1).normalize() * radius;
                    Shape::new(vec![Part { solid: Solid::Sphere { radius }, at, turn: Quat::IDENTITY }])
                } else {
                    Shape::new(fingers.iter().map(|d| self.segments(*d, out[*d])[2]).collect())
                };
                let shape = shape.expect("has a size");
                if radius > 0. {
                    for &d in fingers {
                        out[d] = self.touch(d, out[d], &shape);
                    }
                }
                out[THUMB] = self.thumb_on(&shape, out[THUMB], None);
                return out;
            }
        };
        let Some(bends) = held else { return out };
        std::array::from_fn(|d| self.straight_bends(d, bends[d]))
    }

    /// Degrees from rest, for degrees from a straight digit.
    fn rest_bends(&self, d: usize, bends: Bends) -> Bends {
        let (straight, toward) = (self.hand.straight(d), self.hand.toward_thumb(d));
        std::array::from_fn(|i| straight[i] + bends[i] * if i == 3 { toward } else { 1. })
    }
    fn straight_bends(&self, d: usize, bends: Bends) -> Bends {
        let (straight, toward) = (self.hand.straight(d), self.hand.toward_thumb(d));
        std::array::from_fn(|i| (bends[i] - straight[i]) * if i == 3 { toward } else { 1. })
    }

    /// How far the palm swells out of the plane of the hand.
    fn heights(&self) -> HashMap<[i32; 2], f32> {
        let mut map = HashMap::new();
        let HandProfile { along, across, normal, .. } = self.hand;
        let thumb = self.pose(THUMB, self.hand.straight(THUMB));
        // The skin between the fingers moves with them.
        let end = self.hand.size() - 1.5 * CELL;
        for p in self.palm.iter().chain(&self.between).map(|p| p.at(&thumb)).filter(|p| p.dot(along) < end) {
            let [x, y] = [p.dot(along), p.dot(across)].map(|v| (v / CELL).round() as i32);
            // Points can be further apart than cells, so each counts for the cells around it too.
            for cell in (-1..=1).flat_map(|i| (-1..=1).map(move |j| [x + i, y + j])) {
                let height = map.entry(cell).or_insert(f32::MIN);
                *height = p.dot(normal).max(*height);
            }
        }
        map
    }

    /// Curl a finger until it touches the palm, then its last joint on its own.
    fn fold(&self, d: usize, bends: Bends, palm: &HashMap<[i32; 2], f32>) -> Bends {
        let HandProfile { along, across, normal, .. } = self.hand;
        let free = |bends: Bends| {
            self.points(d, 1, self.pose(d, self.rest_bends(d, bends))).all(|p| {
                let cell = [p.dot(along), p.dot(across)].map(|v| (v / CELL).round() as i32);
                palm.get(&cell).is_none_or(|height| p.dot(normal) > height - TOUCH)
            })
        };
        let limits = self.hand.finger_limits(d);
        let at = |t: f32| bends.map(|v| v * t);
        // Straight fingers are beside the palm, so only what follows a free pose counts.
        let mut best = (0..=60).map(|i| at(i as f32 / 60.)).take_while(|b| free(*b)).last().unwrap_or(bends);
        for joint in [1, 2] {
            for _ in 0..40 {
                let mut next = best;
                next[joint] += 1.;
                if self.rest_bends(d, next)[joint] > limits[joint][1] || next[joint] > bends[joint] + 10. || !free(next) {
                    break;
                }
                best = next;
            }
        }
        best
    }

    /// The segments of a digit as round parts, in the frame of the hand.
    pub fn segments(&self, d: usize, bends: Bends) -> [Part; 3] {
        let (still, now) = (self.pose(d, self.hand.straight(d)), self.pose(d, self.rest_bends(d, bends)));
        let lengths = self.hand.digits[d].map_or([0.03; 3], |digit| digit.lengths);
        std::array::from_fn(|s| {
            let into = still[s].inverse();
            let skin: Vec<_> = self.digits[d][s].iter().map(|p| into.transform_point3(p.at(&still)).with_x(0.)).collect();
            let count = skin.len().max(1) as f32;
            let middle = skin.iter().sum::<Vec3>() / count;
            let radius = (skin.iter().map(|p| p.distance(middle)).sum::<f32>() / count).max(0.004);
            let turn = Quat::from_mat3a(&now[s].matrix3).normalize() * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            // The round end of a fingertip is part of its length, and joints overlap.
            let half = if s == 2 { lengths[s] / 2. } else { lengths[s] / 2. + radius / 2. };
            Part { solid: Solid::Capsule { radius, half: half.max(radius) }, at: now[s].transform_point3(middle.with_x(lengths[s] / 2.)), turn }
        })
    }

    /// The pad of a fingertip and the direction that it faces.
    fn pad(&self, d: usize, bends: Bends) -> (Vec3, Vec3) {
        let part = self.segments(d, bends)[2];
        let faces = self.pose(d, self.rest_bends(d, bends))[2].transform_vector3(Vec3::Y).normalize();
        (part.at + faces * part.solid.half().x, faces)
    }

    /// Bend a finger around its preset until its last segment touches.
    fn touch(&self, d: usize, bends: Bends, shape: &Shape) -> Bends {
        let handle = Handle { turn: Quat::IDENTITY, middle: Vec3::ZERO, half: Vec3::ZERO, shape };
        // Skin inside the shape is worse than a gap.
        let miss = |b: &Bends| {
            let gap = handle.nearest(self.points(d, 2, self.pose(d, self.rest_bends(d, *b))));
            gap.max(-gap * 5.)
        };
        let tries = (0..=60).map(|i| [0, 1].map(|j| bends[j] - 15. + i as f32 * 0.5)).map(|[base, middle]| [base, middle, bends[2], bends[3], bends[4]]);
        tries.min_by(|a, b| miss(a).total_cmp(&miss(b))).unwrap_or(bends)
    }

    /// The thumb closest to its preset that touches the shape with its last segment and does not sink in. Its tip lies
    /// over `top`, further out of the palm.
    fn thumb_on(&self, shape: &Shape, wanted: Bends, top: Option<Vec3>) -> Bends {
        let handle = Handle { turn: Quat::IDENTITY, middle: Vec3::ZERO, half: Vec3::ZERO, shape };
        let (start, wanted) = (self.hand.straight(THUMB), self.rest_bends(THUMB, wanted));
        let length = self.hand.digits[THUMB].map_or(0.03, |digit| digit.lengths[2]);
        let found = self.search(start, wanted, |bends, bound| {
            let segments = self.pose(THUMB, bends);
            let off = top.map_or(0., |top| {
                let from = segments[2].transform_point3(Vec3::X * length / 2.) - top;
                (-from.dot(self.hand.normal)).max(0.) * 5000. + from.dot(self.hand.across).abs() * 300.
            });
            let away: f32 = bends.iter().zip(wanted).map(|(a, b)| (a - b).abs()).sum::<f32>() * 0.02 + off;
            if away >= bound {
                return away;
            }
            let tip = handle.nearest(self.points(THUMB, 2, segments));
            let all = handle.nearest(self.points(THUMB, 0, segments)).min(tip);
            away + tip.max(0.) * 1000. + (-all).max(0.) * 5000.
        });
        self.straight_bends(THUMB, found)
    }
}
