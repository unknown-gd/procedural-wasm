// One job owns this instance until Dreamwork has copied its result.
#include <stdint.h>

#define EXPORT(name) __attribute__((export_name(#name)))
#define LIMIT 1048576
#define FLOOR __builtin_floor
#define SQRT __builtin_sqrt
#define FINITE __builtin_isfinite

static double output[LIMIT];
EXPORT(output_ptr) double *output_ptr(void) { return output; }

// LuaJIT bit operations wrap to the low word. Use unsigned products throughout.
static uint32_t mix(uint32_t n) {
    n = (n ^ (n >> 16)) * 25173u;
    n = (n ^ (n >> 11)) * 13849u;
    return n ^ (n >> 15);
}

static double unit(uint32_t n) {
    return (int32_t)n / 4294967296.0 + 0.5;
}

static uint32_t cell(uint32_t seed, uint32_t x, uint32_t y) {
    return mix(mix(seed + x) + y);
}

enum Algorithm { VALUE, PERLIN, SIMPLEX, TRIANGLE, CELLULAR };
static uint16_t perm[65536];
static uint32_t mask, cached_seed;
static double offsets[65536][3];

static void prepare(uint32_t seed, unsigned size) {
    if (!size) {
        mask = 0;
        return;
    }
    if (mask == size - 1 && cached_seed == seed) return;
    mask = size - 1;
    cached_seed = seed;
    for (unsigned i = 0; i < size; i++) perm[i] = i;
    for (unsigned i = mask; i; i--) {
        unsigned j = unit(mix(seed + i)) * (i + 1);
        uint16_t tmp = perm[i];
        perm[i] = perm[j];
        perm[j] = tmp;
    }
    for (unsigned i = 0; i < size; i++) {
        uint32_t x = mix(seed + i * 3), y = mix(x + 1);
        offsets[i][0] = unit(x);
        offsets[i][1] = unit(y);
        offsets[i][2] = unit(mix(y + 2));
    }
}

static double lattice(uint32_t seed, uint32_t x, uint32_t y, uint32_t z) {
    if (!mask) return unit(mix(cell(seed, x, y) + z));
    unsigned row = perm[(y + perm[z & mask]) & mask];
    return (perm[(x + row) & mask] + 0.5) / (mask + 1);
}

static const int8_t gradients[16][3] = {
    {1,1,0}, {-1,1,0}, {1,-1,0}, {-1,-1,0},
    {1,0,1}, {-1,0,1}, {1,0,-1}, {-1,0,-1},
    {0,1,1}, {0,-1,1}, {0,1,-1}, {0,-1,-1},
    {1,1,0}, {0,-1,1}, {-1,1,0}, {0,-1,-1}
};

static double dot(unsigned i, double x, double y, double z) {
    return gradients[i][0]*x + gradients[i][1]*y + gradients[i][2]*z;
}

static double fade(double t) { return t*t*t*(t*(t*6-15)+10); }
static double lerp(double t, double a, double b) { return a + (b-a)*t; }

// Consecutive samples on a row usually share all four or eight corners.
typedef struct {
    int64_t column;
    double values[8];
} Row;

static double plane(const double *v, int perlin, double x, double y, double z, double u, double t) {
    if (!perlin) return lerp(t, lerp(u,v[0],v[1]), lerp(u,v[2],v[3]));
    double a = dot(v[0],x,y,z), b = dot(v[1],x-1,y,z);
    double c = dot(v[2],x,y-1,z), d = dot(v[3],x-1,y-1,z);
    return lerp(t,lerp(u,a,b),lerp(u,c,d));
}

static double grid(Row *row, uint32_t seed, int perlin, double x, double y, double z, int flat) {
    int64_t i = FLOOR(x), j = FLOOR(y), k = FLOOR(z);
    if (i != row->column) {
        row->column = i;
        for (int q = 0; q < (flat ? 4 : 8); q++) {
            double n = lattice(seed, i+(q&1), j+((q>>1)&1), k+(q>>2));
            row->values[q] = perlin ? (unsigned)(n*16) : n;
        }
    }

    x -= i; y -= j; z -= k;
    double u = fade(x), t = fade(y);
    double v = plane(row->values,perlin,x,y,z,u,t);
    if (!flat) v = lerp(fade(z),v,plane(row->values+4,perlin,x,y,z-1,u,t));
    return perlin ? v : 2*v-1;
}

static double corner(uint32_t seed, uint32_t i, uint32_t j, uint32_t k,
                     double x, double y, double z, int triangle) {
    double w = 0.5 - x*x - y*y - z*z;
    if (w <= 0) return 0;
    unsigned index;
    if (triangle) {
        double n = mask ? (perm[(i + perm[j & mask]) & mask] + 0.5) / (mask+1)
                        : unit(cell(seed,i,j));
        index = n*12;
    } else {
        index = lattice(seed,i,j,k)*16;
    }
    w *= w;
    return w*w*dot(index,x,y,z);
}

static double simplex(uint32_t seed, double x, double y, double z, int triangle) {
    double skew = triangle ? (x+y)*((SQRT(3.0)-1)/2) : (x+y+z)/3;
    int64_t i = FLOOR(x+skew), j = FLOOR(y+skew), k = triangle ? 0 : FLOOR(z+skew);
    double g = (3-SQRT(3.0))/6;
    double shift = triangle ? (i+j)*g : (i+j+k)/6.0;
    x = x-i+shift; y = y-j+shift;
    if (triangle) {
        int a = x > y, b = 1-a;
        return 70*(corner(seed,i,j,0,x,y,0,1)
                 + corner(seed,i+a,j+b,0,x-a+g,y-b+g,0,1)
                 + corner(seed,i+1,j+1,0,x-1+2*g,y-1+2*g,0,1));
    }
    z = z-k+shift;
    int a = x >= y && x >= z, b = y > x && y >= z, c = 1-a-b;
    int d = x >= y || x >= z, e = y > x || y >= z, f = 2-d-e;
    return 32*(corner(seed,i,j,k,x,y,z,0)
             + corner(seed,i+a,j+b,k+c,x-a+1./6,y-b+1./6,z-c+1./6,0)
             + corner(seed,i+d,j+e,k+f,x-d+1./3,y-e+1./3,z-f+1./3,0)
             + corner(seed,i+1,j+1,k+1,x-.5,y-.5,z-.5,0));
}

static double cellular(uint32_t seed, double x, double y, double z, int flat) {
    double nearest = 1;
    int64_t ix = FLOOR(x), iy = FLOOR(y), iz = FLOOR(z);
    for (int64_t i = ix-1; i <= ix+1; i++) {
        for (int64_t j = iy-1; j <= iy+1; j++) {
            uint32_t hash = mask ? perm[(j + perm[i & mask]) & mask] : cell(seed,i,j);
            for (int64_t k = iz-!flat; k <= iz+!flat; k++) {
                uint32_t h = hash + k*3;
                double *p = offsets[perm[(hash+k) & mask]];
                double dx = i + (mask ? p[0] : unit(mix(h))) - x;
                double dy = j + (mask ? p[1] : unit(mix(h+1))) - y;
                double dz = flat ? 0 : k + (mask ? p[2] : unit(mix(h+2))) - z;
                double dist = dx*dx + dy*dy + dz*dz;
                if (dist < nearest) nearest = dist;
            }
        }
    }
    return 1-2*SQRT(nearest);
}

// IDs 0..4 preserve existing Dreamwork fields. IDs 5..10 use Rust FastNoise Lite.
extern int fastnoise_grid(double *, int32_t, unsigned, int, double, double, double,
                          double, double, double, unsigned, unsigned, unsigned, int);

EXPORT(fill) int fill(uint32_t seed, unsigned algorithm, unsigned size, unsigned octaves,
                      double frequency, double lacunarity, double persistence,
                      double x, double y, double z, unsigned width, unsigned height,
                      unsigned depth, int flat) {
    if (algorithm > 10 || (algorithm > CELLULAR && size) || !octaves || octaves > 32 ||
        (size && (size < 256 || size > 65536 || (size & (size-1)))) ||
        !(frequency > 0 && lacunarity > 0 && persistence >= 0 && persistence <= 1) ||
        (flat && (depth != 1 || z != 0))) return -1;
    if (!width || !height || !depth) return 0;
    if (width > LIMIT / height / depth) return -1;

    if (algorithm > CELLULAR) {
        if (!FINITE(x) || !FINITE(y) || !FINITE(z)) return -1;
        return fastnoise_grid(output, (int32_t)seed, algorithm, octaves, frequency,
                              lacunarity, persistence, x, y, z, width, height, depth, flat);
    }

    prepare(seed,size);
    unsigned count = width*height*depth;
    double amplitude = 1, weight = 0;
    for (unsigned o = 0; o < octaves && amplitude; o++) {
        // Stay in the exact integer range of LuaJIT bit conversions.
        double bound = 0x1p48;
        if (!((__builtin_fabs(x)+width)*frequency < bound &&
              (__builtin_fabs(y)+height)*frequency < bound &&
              (__builtin_fabs(z)+depth)*frequency < bound)) return -2;

        unsigned index = 0;
        for (unsigned k = 0; k < depth; k++) {
            double sz = (z+k)*frequency;
            for (unsigned j = 0; j < height; j++) {
                Row row;
                row.column = INT64_MIN;
                double sy = (y+j)*frequency;
                for (unsigned i = 0; i < width; i++) {
                    double sx = (x+i)*frequency, value;
                    if (algorithm <= PERLIN)
                        value = grid(&row,seed,algorithm,sx,sy,sz,flat);
                    else if (algorithm == CELLULAR)
                        value = cellular(seed,sx,sy,sz,flat);
                    else
                        value = simplex(seed,sx,sy,sz,flat && algorithm == TRIANGLE);
                    output[index] = o ? output[index]+amplitude*value : value;
                    index++;
                }
            }
        }
        weight += amplitude;
        frequency *= lacunarity;
        amplitude *= persistence;
    }
    if (weight != 1)
        for (unsigned i = 0; i < count; i++) output[i] /= weight;
    return count;
}

// Priority thinning includes the halo beyond the requested half-open bounds.
static int spaced(uint32_t seed, int64_t i, int64_t j, double x, double y,
                  int32_t priority, double distance) {
    int radius = __builtin_ceil(distance);
    for (int a = -radius; a <= radius; a++) {
        for (int b = -radius; b <= radius; b++) {
            uint32_t hash = cell(seed,i+a,j+b);
            int32_t other = mix(hash);
            if (other < priority || (other == priority && (a > 0 || (!a && b >= 0)))) continue;
            uint32_t h = mix(hash+3);
            double dx = i+a+unit(h)-x, dy = j+b+unit(mix(h))-y;
            if (dx*dx + dy*dy < distance*distance) return 0;
        }
    }
    return 1;
}

EXPORT(scatter) int scatter(uint32_t seed, int candidates, double size, double distance,
                            double left, double bottom, double right, double top) {
    if (!(size > 0 && FINITE(size) && distance >= 0 && distance <= 2 &&
          (candidates == 1 || candidates == 16) && left <= right && bottom <= top &&
          left/size >= -0x1p31 && bottom/size >= -0x1p31 &&
          right/size <= 0x1p31 && top/size <= 0x1p31)) return -1;
    if (left == right || bottom == top) return 0;
    int64_t x0 = FLOOR(left/size), y0 = FLOOR(bottom/size);
    int64_t x1 = __builtin_ceil(right/size), y1 = __builtin_ceil(top/size);
    if (x1 <= x0 || y1 <= y0) return 0;
    if (x1-x0 > LIMIT/2/candidates/(y1-y0)) return -1;
    unsigned n = 0;
    for (int64_t i = x0; i < x1; i++) {
        for (int64_t j = y0; j < y1; j++) {
            uint32_t hash = cell(seed,i,j);
            for (int t = 1; t <= candidates; t++) {
                uint32_t h = mix(hash+t*3);
                double x = i+unit(h), y = j+unit(mix(h));
                double px = x*size, py = y*size;
                if (px < left || px >= right || py < bottom || py >= top) continue;
                if (distance && !spaced(seed,i,j,x,y,mix(hash),distance)) continue;
                output[n++] = px;
                output[n++] = py;
            }
        }
    }
    return n;
}
