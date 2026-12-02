use xhape_project::vj::Transform;

/// Maps points in composition space back to the original source UVs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    u: [f32; 3],
    v: [f32; 3],
    pub(crate) bounds: [f32; 4],
}

impl Projection {
    /// Builds the inverse of fit → clip → layer. An empty crop or collapsed picture has no area.
    pub fn new(
        place: [f32; 4],
        clip: Transform,
        layer: Transform,
        crop: [f32; 4],
        composition: (u32, u32),
    ) -> Option<Self> {
        let [left, top, right, bottom] = crop;
        let bounds = [left, top, 1.0 - right, 1.0 - bottom];
        if bounds[0] >= bounds[2] || bounds[1] >= bounds[3] {
            return None;
        }
        let clip = Spatial::new(place, clip, composition);
        let layer = Spatial::new([0.0, 0.0, 1.0, 1.0], layer, composition);
        let [x, y, w, h] = place;
        let [ox, oy] = layer.apply(clip.apply([x, y]));
        let [ux, uy] = layer.vector(clip.vector([w, 0.0]));
        let [vx, vy] = layer.vector(clip.vector([0.0, h]));
        let det = ux * vy - uy * vx;
        if det <= f32::MIN_POSITIVE {
            return None;
        }
        let (a, b, c, d) = (vy / det, -vx / det, -uy / det, ux / det);
        Some(Self {
            u: [a, b, -(a * ox + b * oy)],
            v: [c, d, -(c * ox + d * oy)],
            bounds,
        })
    }

    /// Works on homogeneous UVs too, preserving the perspective weight for output slices.
    pub(crate) fn map(self, [x, y, weight]: [f32; 3]) -> [f32; 3] {
        let row = |[a, b, c]: [f32; 3]| a * x + b * y + c * weight;
        [row(self.u), row(self.v), weight]
    }

    pub(crate) fn contains(self, u: f32, v: f32) -> bool {
        let [left, top, right, bottom] = self.bounds;
        (left..=right).contains(&u) && (top..=bottom).contains(&v)
    }

    pub fn covers_composition(self) -> bool {
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .into_iter()
            .all(|[x, y]| {
                let [u, v, _] = self.map([x, y, 1.0]);
                self.contains(u, v)
            })
    }
}

struct Spatial {
    pivot: [f32; 2],
    position: [f32; 2],
    x: [f32; 2],
    y: [f32; 2],
}

impl Spatial {
    fn new([x, y, w, h]: [f32; 4], transform: Transform, composition: (u32, u32)) -> Self {
        // Rotate in physical pixels so a right angle stays a right angle on a widescreen canvas.
        let aspect = composition.0.max(1) as f32 / composition.1.max(1) as f32;
        let (sin, cos) = transform.rotation.to_radians().sin_cos();
        let sx = transform.scale * transform.scale_x;
        let sy = transform.scale * transform.scale_y;
        Self {
            pivot: [
                x + w * (0.5 + transform.anchor[0]),
                y + h * (0.5 + transform.anchor[1]),
            ],
            position: transform.position,
            x: [cos * sx, -sin * sy / aspect],
            y: [sin * sx * aspect, cos * sy],
        }
    }

    fn vector(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.x[0] * x + self.x[1] * y, self.y[0] * x + self.y[1] * y]
    }

    fn apply(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [px, py] = self.pivot;
        let [tx, ty] = self.position;
        let [dx, dy] = self.vector([x - px, y - py]);
        [px + dx + tx, py + dy + ty]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clip_rotates_around_its_anchor_before_the_layer_moves_it() {
        let clip = Transform {
            anchor: [-0.5, -0.5],
            rotation: 90.0,
            ..Default::default()
        };
        let layer = Transform {
            position: [0.5, 0.0],
            ..Default::default()
        };
        let projection =
            Projection::new([0.0, 0.0, 1.0, 1.0], clip, layer, [0.0; 4], (16, 8)).unwrap();
        let [u, v, _] = projection.map([0.25, 0.5, 1.0]);
        assert!((u - 0.25).abs() < 1e-6);
        assert!((v - 0.5).abs() < 1e-6);
    }
}
