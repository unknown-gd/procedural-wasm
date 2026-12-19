use super::{cell, mix, unit, LIMIT, OUTPUT};
use libm::{ceil, floor};

fn candidate(hash: u32, i: i64, j: i64, t: u32) -> (f64, f64) {
    let h = mix(hash.wrapping_add(t * 3));
    (i as f64 + unit(h), j as f64 + unit(mix(h)))
}

// Include neighbors outside the requested bounds so adjacent tiles agree.
fn spaced(seed: u32, i: i64, j: i64, x: f64, y: f64, priority: i32, distance: f64) -> bool {
    let radius = ceil(distance) as i64;
    for a in -radius..=radius {
        for b in -radius..=radius {
            let hash = cell(seed, i + a, j + b);
            let other = mix(hash) as i32;
            if other < priority || (other == priority && (a, b) >= (0, 0)) {
                continue;
            }
            let (nx, ny) = candidate(hash, i + a, j + b, 1);
            let dx = nx - x;
            let dy = ny - y;
            if dx * dx + dy * dy < distance * distance {
                return false;
            }
        }
    }
    true
}

#[no_mangle]
pub extern "C" fn scatter(
    seed: u32,
    candidates: i32,
    size: f64,
    distance: f64,
    left: f64,
    bottom: f64,
    right: f64,
    top: f64,
) -> i32 {
    let bound = (1u64 << 31) as f64;
    if !(size > 0.
        && size.is_finite()
        && (0.0..=2.0).contains(&distance)
        && matches!(candidates, 1 | 16)
        && left <= right
        && bottom <= top
        && left / size >= -bound
        && bottom / size >= -bound
        && right / size <= bound
        && top / size <= bound)
    {
        return -1;
    }
    if left == right || bottom == top {
        return 0;
    }
    let x0 = floor(left / size) as i64;
    let y0 = floor(bottom / size) as i64;
    let x1 = ceil(right / size) as i64;
    let y1 = ceil(top / size) as i64;
    if x1 <= x0 || y1 <= y0 {
        return 0;
    }
    if x1 - x0 > LIMIT as i64 / 2 / candidates as i64 / (y1 - y0) {
        return -1;
    }
    // SAFETY: The instance runs only one job at a time (see fill).
    let output = unsafe { &mut *(&raw mut OUTPUT) };
    let mut n = 0;
    for i in x0..x1 {
        for j in y0..y1 {
            let hash = cell(seed, i, j);
            for t in 1..=candidates as u32 {
                let (x, y) = candidate(hash, i, j, t);
                let (px, py) = (x * size, y * size);
                if px < left || px >= right || py < bottom || py >= top {
                    continue;
                }
                if distance != 0. && !spaced(seed, i, j, x, y, mix(hash) as i32, distance) {
                    continue;
                }
                output[n] = px;
                output[n + 1] = py;
                n += 2;
            }
        }
    }
    n as i32
}
