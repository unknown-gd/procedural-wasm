#![no_std]

use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// Called only by fill() after it checks dimensions and the shared output capacity.
///
/// # Safety
/// out must be writable for width * height * depth doubles, exclusively for this call.
#[no_mangle]
pub unsafe extern "C" fn fastnoise_grid(
    out: *mut f64,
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
    let output = core::slice::from_raw_parts_mut(out, len);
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
