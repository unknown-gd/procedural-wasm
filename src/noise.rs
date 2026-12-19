use super::{cell, mix, unit};
use libm::{floor, sqrt};

pub struct Cache {
    seed: u32,
    mask: usize,
    perm: [u16; 65536],
    offsets: [[f64; 3]; 65536],
}

pub struct Row {
    column: i64,
    values: [f64; 8],
}
impl Row {
    pub fn new() -> Self {
        Self {
            column: i64::MIN,
            values: [0.; 8],
        }
    }
}

fn dot(index: usize, x: f64, y: f64, z: f64) -> f64 {
    const GRADIENTS: [[i8; 3]; 16] = [
        [1, 1, 0],
        [-1, 1, 0],
        [1, -1, 0],
        [-1, -1, 0],
        [1, 0, 1],
        [-1, 0, 1],
        [1, 0, -1],
        [-1, 0, -1],
        [0, 1, 1],
        [0, -1, 1],
        [0, 1, -1],
        [0, -1, -1],
        [1, 1, 0],
        [0, -1, 1],
        [-1, 1, 0],
        [0, -1, -1],
    ];
    let [a, b, c] = GRADIENTS[index];
    a as f64 * x + b as f64 * y + c as f64 * z
}
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6. - 15.) + 10.)
}
fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + (b - a) * t
}

impl Cache {
    pub const EMPTY: Self = Self {
        seed: 0,
        mask: 0,
        perm: [0; 65536],
        offsets: [[0.; 3]; 65536],
    };
    pub fn prepare(&mut self, seed: u32, size: usize) {
        let mask = size.saturating_sub(1);
        if self.mask == mask && self.seed == seed {
            return;
        }
        self.mask = mask;
        self.seed = seed;
        for i in 0..size {
            self.perm[i] = i as u16;
            let x = mix(seed.wrapping_add(i as u32 * 3));
            let y = mix(x.wrapping_add(1));
            self.offsets[i] = [unit(x), unit(y), unit(mix(y.wrapping_add(2)))];
        }
        for i in (1..size).rev() {
            let j = unit(mix(seed.wrapping_add(i as u32))) * (i + 1) as f64;
            self.perm.swap(i, j as usize);
        }
    }
    fn perm(&self, i: i64) -> i64 {
        self.perm[i as usize & self.mask] as i64
    }
    fn normalized(&self, i: i64) -> f64 {
        (self.perm(i) as f64 + 0.5) / (self.mask + 1) as f64
    }
    fn lattice(&self, x: i64, y: i64, z: i64) -> f64 {
        if self.mask == 0 {
            unit(mix(cell(self.seed, x, y).wrapping_add(z as u32)))
        } else {
            self.normalized(x + self.perm(y + self.perm(z)))
        }
    }
    pub fn grid(&self, row: &mut Row, perlin: bool, x: f64, y: f64, z: f64, flat: bool) -> f64 {
        let (i, j, k) = (floor(x) as i64, floor(y) as i64, floor(z) as i64);
        // Consecutive samples on a row usually share all corners.
        if row.column != i {
            row.column = i;
            for q in 0..if flat { 4 } else { 8 } {
                let n = self.lattice(i + (q & 1), j + ((q >> 1) & 1), k + (q >> 2));
                row.values[q as usize] = if perlin { (n * 16.) as usize as f64 } else { n };
            }
        }
        let (x, y, z) = (x - i as f64, y - j as f64, z - k as f64);
        let (u, t) = (fade(x), fade(y));
        let plane = |base: usize, z: f64| {
            let v = &row.values[base..];
            let sample = |q: usize, x, y| {
                if perlin {
                    dot(v[q] as usize, x, y, z)
                } else {
                    v[q]
                }
            };
            lerp(
                t,
                lerp(u, sample(0, x, y), sample(1, x - 1., y)),
                lerp(u, sample(2, x, y - 1.), sample(3, x - 1., y - 1.)),
            )
        };
        let mut v = plane(0, z);
        if !flat {
            v = lerp(fade(z), v, plane(4, z - 1.));
        }
        if perlin {
            v
        } else {
            2. * v - 1.
        }
    }
    pub fn simplex(&self, x: f64, y: f64, z: f64, triangle: bool) -> f64 {
        let skew = if triangle {
            (x + y) * ((sqrt(3.) - 1.) / 2.)
        } else {
            (x + y + z) / 3.
        };
        let i = floor(x + skew) as i64;
        let j = floor(y + skew) as i64;
        let k = if triangle { 0 } else { floor(z + skew) as i64 };
        let g = (3. - sqrt(3.)) / 6.;
        let shift = if triangle {
            (i + j) as f64 * g
        } else {
            (i + j + k) as f64 / 6.
        };
        let x = x - i as f64 + shift;
        let y = y - j as f64 + shift;
        let z = if triangle { 0. } else { z - k as f64 + shift };
        let corner = |a: i64, b: i64, c: i64, offset: f64| {
            let delta = |v: f64, step: i64| {
                if !triangle && offset == 0.5 {
                    v - 0.5
                } else {
                    v - step as f64 + offset
                }
            };
            let dx = delta(x, a);
            let dy = delta(y, b);
            let dz = if triangle { 0. } else { delta(z, c) };
            let w = 0.5 - dx * dx - dy * dy - dz * dz;
            if w <= 0. {
                return 0.;
            }
            let index = if triangle {
                let n = if self.mask == 0 {
                    unit(cell(self.seed, i + a, j + b))
                } else {
                    self.normalized(i + a + self.perm(j + b))
                };
                n * 12.
            } else {
                self.lattice(i + a, j + b, k + c) * 16.
            };
            let w = w * w;
            w * w * dot(index as usize, dx, dy, dz)
        };
        let first = corner(0, 0, 0, 0.);
        if triangle {
            let a = (x > y) as i64;
            return 70. * (first + corner(a, 1 - a, 0, g) + corner(1, 1, 0, 2. * g));
        }
        let a = (x >= y && x >= z) as i64;
        let b = (y > x && y >= z) as i64;
        let d = (x >= y || x >= z) as i64;
        let e = (y > x || y >= z) as i64;
        32. * (first
            + corner(a, b, 1 - a - b, 1. / 6.)
            + corner(d, e, 2 - d - e, 1. / 3.)
            + corner(1, 1, 1, 0.5))
    }
    pub fn cellular(&self, x: f64, y: f64, z: f64, flat: bool) -> f64 {
        let mut nearest = 1.;
        let (ix, iy, iz) = (floor(x) as i64, floor(y) as i64, floor(z) as i64);
        let radius = (!flat) as i64;
        for i in ix - 1..=ix + 1 {
            for j in iy - 1..=iy + 1 {
                let hash = if self.mask == 0 {
                    cell(self.seed, i, j) as i64
                } else {
                    self.perm(j + self.perm(i))
                };
                for k in iz - radius..=iz + radius {
                    let [a, b, c] = if self.mask == 0 {
                        let h = (hash + k * 3) as u32;
                        [
                            unit(mix(h)),
                            unit(mix(h.wrapping_add(1))),
                            unit(mix(h.wrapping_add(2))),
                        ]
                    } else {
                        self.offsets[self.perm(hash + k) as usize]
                    };
                    let dx = i as f64 + a - x;
                    let dy = j as f64 + b - y;
                    let dz = if flat { 0. } else { k as f64 + c - z };
                    let dist = dx * dx + dy * dy + dz * dz;
                    if dist < nearest {
                        nearest = dist;
                    }
                }
            }
        }
        1. - 2. * sqrt(nearest)
    }
}
