//! Perspective-correct texture mapping. Only the front face on each axis can be visible.
#[derive(Default)]
pub(super) struct Cube {
    pub pixels: Vec<u32>,
    pub angle: f32,
}

impl Cube {
    pub fn render(&mut self, texture: &[u32], distance: f32, elapsed: f32) -> &[u32] {
        const SIDE: usize = 480;
        self.pixels.resize(SIDE * SIDE, 0);
        self.pixels.fill(0);
        self.angle = (self.angle + elapsed * 0.1).rem_euclid(std::f32::consts::TAU);
        let (sx, cx) = (0.4 + self.angle * 3.).sin_cos();
        let (sy, cy) = (0.6 + self.angle * 2.).sin_cos();
        let (sz, cz) = (self.angle * 4.).sin_cos();
        let rotate = |[x, y, z]: [f32; 3]| {
            let (y, z) = (cx * y - sx * z, sx * y + cx * z);
            let (x, z) = (cy * x + sy * z, cy * z - sy * x);
            [cz * x - sz * y, sz * x + cz * y, z]
        };
        let center = SIDE as f32 / 2.;
        for axis in 0..3 {
            for sign in [-1., 1.] {
                let mut normal = [0.; 3];
                normal[axis] = sign;
                let nz = rotate(normal)[2];
                if nz * distance <= 1. {
                    continue;
                }
                let point = |u: f32, v: f32| {
                    let mut p = normal;
                    p[(axis + 1) % 3] = sign * (2. * u - 1.);
                    p[(axis + 2) % 3] = 2. * v - 1.;
                    let [x, y, z] = rotate(p);
                    let q = 1. / (distance - z);
                    [
                        center + 480. * x * q,
                        center + 480. * y * q,
                        q,
                        u * q,
                        v * q,
                    ]
                };
                let a = point(0., 0.);
                let c = point(1., 1.);
                for b in [point(1., 0.), point(0., 1.)] {
                    let bounds = |i: usize| {
                        a[i].min(b[i]).min(c[i]) as usize
                            ..(a[i].max(b[i]).max(c[i]).ceil() as usize).min(SIDE)
                    };
                    let (bx, by, cx, cy) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
                    let det = bx * cy - by * cx;
                    if det.abs() < 0.001 {
                        continue;
                    }
                    for y in bounds(1) {
                        for x in bounds(0) {
                            let (dx, dy) = (x as f32 - a[0], y as f32 - a[1]);
                            let s = (dx * cy - dy * cx) / det;
                            let t = (dy * bx - dx * by) / det;
                            if s < 0. || t < 0. || s + t > 1.00001 {
                                continue;
                            }
                            let lerp = |i: usize| a[i] + s * (b[i] - a[i]) + t * (c[i] - a[i]);
                            let uv = |i| ((255. * lerp(i) / lerp(2)) as usize).min(255);
                            let color = texture[uv(3) + 256 * uv(4)];
                            let gain = (150. + 105. * nz) as u32;
                            let shade = |mask| (((color & mask) * gain) >> 8) & mask;
                            self.pixels[y * SIDE + x] = shade(0xff00ff) | shade(0xff00);
                        }
                    }
                }
            }
        }
        &self.pixels
    }
}

#[test]
fn zoom_changes_projected_area() {
    let mut cube = Cube::default();
    let texture = vec![0xffffff; 65536];
    let mut area = |z| {
        cube.render(&texture, z, 0.)
            .iter()
            .filter(|&&c| c != 0)
            .count()
    };
    assert!(area(4.) > area(7.));
    assert!(area(7.) > 1000);
}
