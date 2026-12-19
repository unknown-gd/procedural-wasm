#![no_std]

use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

fn fastnoise_grid(
    output: &mut [f64],
    seed: i32,
    algorithm: u32,
    octaves: i32,
    frequency: f64,
    lacunarity: f64,
    persistence: f64,
    x: f64,
    y: f64,
    z: f64,
    width: u32,
    height: u32,
    depth: u32,
    flat: i32,
) -> i32 {
    let kind = match algorithm {
        5 => NoiseType::OpenSimplex2,
        6 => NoiseType::OpenSimplex2S,
        7 => NoiseType::Cellular,
        8 => NoiseType::Perlin,
        9 => NoiseType::ValueCubic,
        10 => NoiseType::Value,
        _ => return -1,
    };

    let frequency = frequency as f32;
    let lacunarity = lacunarity as f32;
    if !frequency.is_finite() || !lacunarity.is_finite() || frequency <= 0.0 || lacunarity <= 0.0 {
        return -1;
    }
    // Leave room for simplex skew and neighbor offsets in signed lattice coordinates.
    let extent = (x.abs() + width as f64)
        .max(y.abs() + height as f64)
        .max(z.abs() + depth as f64);
    let mut scale = frequency as f64;
    for _ in 0..octaves {
        if !(extent * scale < 536870912.0) {
            return -1;
        }
        scale *= lacunarity as f64;
    }

    let mut noise = FastNoiseLite::with_seed(seed);
    noise.set_noise_type(Some(kind));
    noise.set_frequency(Some(frequency));
    if octaves > 1 {
        noise.set_fractal_type(Some(FractalType::FBm));
        noise.set_fractal_octaves(Some(octaves));
        noise.set_fractal_lacunarity(Some(lacunarity));
        noise.set_fractal_gain(Some(persistence as f32));
    }

    let len = (width * height * depth) as usize;
    for (k, plane) in output
        .chunks_exact_mut((width * height) as usize)
        .enumerate()
    {
        for (j, row) in plane.chunks_exact_mut(width as usize).enumerate() {
            let sy = y + j as f64;
            for (i, sample) in row.iter_mut().enumerate() {
                let sx = x + i as f64;
                *sample = if flat != 0 {
                    noise.get_noise_2d(sx, sy)
                } else {
                    noise.get_noise_3d(sx, sy, z + k as f64)
                } as f64;
            }
        }
    }
    len as i32
}

mod noise;
mod scatter;

const LIMIT: usize = 1 << 20;
static mut OUTPUT: [f64; LIMIT] = [0.; LIMIT];
static mut CACHE: noise::Cache = noise::Cache::EMPTY;

#[no_mangle]
pub extern "C" fn output_ptr() -> *mut f64 {
    (&raw mut OUTPUT).cast()
}

// Each Wasm instance runs one synchronous job at a time, with no host imports
// that could reenter these exports. The host copies results between calls.
#[no_mangle]
pub extern "C" fn fill(
    seed: u32,
    algorithm: u32,
    size: u32,
    octaves: i32,
    mut frequency: f64,
    lacunarity: f64,
    persistence: f64,
    x: f64,
    y: f64,
    z: f64,
    width: u32,
    height: u32,
    depth: u32,
    flat: i32,
) -> i32 {
    if algorithm > 10
        || (algorithm > 4 && size != 0)
        || !(1..=32).contains(&octaves)
        || (size != 0 && (!(256..=65536).contains(&size) || !size.is_power_of_two()))
        || !(frequency > 0. && lacunarity > 0. && (0.0..=1.0).contains(&persistence))
        || (flat != 0 && (depth != 1 || z != 0.))
    {
        return -1;
    }
    if width == 0 || height == 0 || depth == 0 {
        return 0;
    }
    if width > LIMIT as u32 / height / depth {
        return -1;
    }
    let count = (width * height * depth) as usize;
    // SAFETY: See instance ownership above. The capacity check bounds count.
    let output = unsafe { core::slice::from_raw_parts_mut(output_ptr(), count) };
    if algorithm > 4 {
        if !(x.is_finite() && y.is_finite() && z.is_finite()) {
            return -1;
        }
        return fastnoise_grid(
            output,
            seed as i32,
            algorithm,
            octaves,
            frequency,
            lacunarity,
            persistence,
            x,
            y,
            z,
            width,
            height,
            depth,
            flat,
        );
    }
    // SAFETY: CACHE is disjoint from OUTPUT and exclusive to this job.
    let cache = unsafe { &mut *(&raw mut CACHE) };
    cache.prepare(seed, size as usize);
    let mut amplitude = 1.;
    let mut weight = 0.;
    for octave in 0..octaves {
        if amplitude == 0. {
            break;
        }
        // Stay in the exact integer range of LuaJIT bit conversions.
        let bound = (1u64 << 48) as f64;
        if !((x.abs() + width as f64) * frequency < bound
            && (y.abs() + height as f64) * frequency < bound
            && (z.abs() + depth as f64) * frequency < bound)
        {
            return -2;
        }
        for (k, plane) in output
            .chunks_exact_mut((width * height) as usize)
            .enumerate()
        {
            let sz = (z + k as f64) * frequency;
            for (j, row) in plane.chunks_exact_mut(width as usize).enumerate() {
                let sy = (y + j as f64) * frequency;
                let mut corners = noise::Row::new();
                for (i, sample) in row.iter_mut().enumerate() {
                    let sx = (x + i as f64) * frequency;
                    let value = match algorithm {
                        0 | 1 => cache.grid(&mut corners, algorithm == 1, sx, sy, sz, flat != 0),
                        4 => cache.cellular(sx, sy, sz, flat != 0),
                        _ => cache.simplex(sx, sy, sz, flat != 0 && algorithm == 3),
                    };
                    *sample = if octave == 0 {
                        value
                    } else {
                        *sample + amplitude * value
                    };
                }
            }
        }
        weight += amplitude;
        frequency *= lacunarity;
        amplitude *= persistence;
    }
    if weight != 1. {
        for sample in output {
            *sample /= weight;
        }
    }
    count as i32
}

// LuaJIT bit operations wrap to the low word.
fn mix(n: u32) -> u32 {
    let n = (n ^ (n >> 16)).wrapping_mul(25173);
    let n = (n ^ (n >> 11)).wrapping_mul(13849);
    n ^ (n >> 15)
}
fn unit(n: u32) -> f64 {
    n as i32 as f64 / 4294967296.0 + 0.5
}
fn cell(seed: u32, x: i64, y: i64) -> u32 {
    mix(mix(seed.wrapping_add(x as u32)).wrapping_add(y as u32))
}
