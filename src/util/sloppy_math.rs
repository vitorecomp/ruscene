//! Math functions that trade accuracy for speed, Lucene's `SloppyMath`.
//!
//! The trig functions are interpolated from look-up tables rather than computed
//! from scratch, which is why they are called sloppy: `cos` and `asin` are
//! accurate to roughly `1e-15` and `1e-7` respectively. The tables themselves
//! are built the first time they are needed.
//!
//! One divergence is worth naming. Lucene builds the tables from Java's
//! `StrictMath`, which is a port of fdlibm, while this port builds them from
//! the platform's libm. A correctly-rounded and a semi-correctly-rounded sine
//! disagree by an ulp for a fair fraction of angles, so the geodesic helpers
//! here reproduce Lucene's results to within a few ulps rather than to the
//! last bit — `tools/geo/java_oracle.sh` measures the difference and bounds it.
//! For a distance that is a few ulps out, the error is around `1e-9` meters,
//! far below the 7cm allowance Lucene itself builds into a radius.

use std::sync::LazyLock;

/// The Earth's equatorial radius in meters, Lucene's `SloppyMath.TO_METERS`.
const TO_METERS: f64 = 6_371_008.771_4;

/// `pi/2` as a pair of doubles, Lucene's `PIO2_HI` / `PIO2_LO`.
const PIO2: f64 = std::f64::consts::FRAC_PI_2;
/// The first 33 bits of `pi/2`, Lucene's `PIO2_HI`.
const PIO2_HI: f64 = f64::from_bits(0x3FF9_21FB_5440_0000);
/// `pi/2 - PIO2_HI`, Lucene's `PIO2_LO`.
const PIO2_LO: f64 = f64::from_bits(0x3DD0_B461_1A62_6331);
const TWOPI_HI: f64 = 4.0 * PIO2_HI;
const TWOPI_LO: f64 = 4.0 * PIO2_LO;

const ONE_DIV_F2: f64 = 1.0 / 2.0;
const ONE_DIV_F3: f64 = 1.0 / 6.0;
const ONE_DIV_F4: f64 = 1.0 / 24.0;

/// The number of entries in the sine and cosine tables.
const SIN_COS_TABS_SIZE: usize = (1 << 11) + 1;
const SIN_COS_DELTA_HI: f64 = TWOPI_HI / (SIN_COS_TABS_SIZE as f64 - 1.0);
const SIN_COS_DELTA_LO: f64 = TWOPI_LO / (SIN_COS_TABS_SIZE as f64 - 1.0);
const SIN_COS_INDEXER: f64 = 1.0 / (SIN_COS_DELTA_HI + SIN_COS_DELTA_LO);

/// Above this magnitude `cos` normalizes the angle the ordinary way instead of
/// using the table, Lucene's `SIN_COS_MAX_VALUE_FOR_INT_MODULO`.
const SIN_COS_MAX_VALUE_FOR_INT_MODULO: f64 = ((i32::MAX >> 9) as f64 / SIN_COS_INDEXER) * 0.99;

/// The number of entries in the arcsine tables.
const ASIN_TABS_SIZE: usize = (1 << 13) + 1;

const ASIN_PIO2_HI: f64 = f64::from_bits(0x3FF9_21FB_5444_2D18);
const ASIN_PIO2_LO: f64 = f64::from_bits(0x3C91_A626_3314_5C07);
const ASIN_PS0: f64 = f64::from_bits(0x3FC5_5555_5555_5555);
const ASIN_PS1: f64 = f64::from_bits(0xBFD4_D612_03EB_6F7D);
const ASIN_PS2: f64 = f64::from_bits(0x3FC9_C155_0E88_4455);
const ASIN_PS3: f64 = f64::from_bits(0xBFA4_8228_B568_8F3B);
const ASIN_PS4: f64 = f64::from_bits(0x3F49_EFE0_7501_B288);
const ASIN_PS5: f64 = f64::from_bits(0x3F02_3DE1_0DFD_F709);
const ASIN_QS1: f64 = f64::from_bits(0xC003_3A27_1C8A_2D4B);
const ASIN_QS2: f64 = f64::from_bits(0x4000_2AE5_9C59_8AC8);
const ASIN_QS3: f64 = f64::from_bits(0xBFE6_066C_1B8D_0159);
const ASIN_QS4: f64 = f64::from_bits(0x3FB3_B8C5_B12E_9282);

/// Converts degrees to radians, Java's `Math.toRadians`.
///
/// The order of operations matters: Java divides before multiplying, which is
/// not the same rounding as `f64::to_radians`'s multiply-then-divide.
pub fn to_radians(degrees: f64) -> f64 {
    degrees / 180.0 * std::f64::consts::PI
}

/// Converts radians to degrees, Java's `Math.toDegrees`.
pub fn to_degrees(radians: f64) -> f64 {
    radians * 180.0 / std::f64::consts::PI
}

/// The sine and cosine look-up tables, built once.
struct TrigTables {
    sin: Vec<f64>,
    cos: Vec<f64>,
}

/// The arcsine look-up tables, built once.
struct AsinTables {
    /// The largest input the tables cover: `sin(73°)`.
    max_value_for_tabs: f64,
    /// The spacing between table entries.
    delta: f64,
    /// The reciprocal of `delta`.
    indexer: f64,
    asin: Vec<f64>,
    der1_div_f1: Vec<f64>,
    der2_div_f2: Vec<f64>,
    der3_div_f3: Vec<f64>,
    der4_div_f4: Vec<f64>,
}

static TRIG: LazyLock<TrigTables> = LazyLock::new(|| {
    let mut sin = vec![0.0; SIN_COS_TABS_SIZE];
    let mut cos = vec![0.0; SIN_COS_TABS_SIZE];
    let pi_index = (SIN_COS_TABS_SIZE - 1) / 2;
    let pi_mul_2_index = 2 * pi_index;
    let pi_mul_0_5_index = pi_index / 2;
    let pi_mul_1_5_index = 3 * pi_index / 2;
    for (i, (sin_slot, cos_slot)) in sin.iter_mut().zip(cos.iter_mut()).enumerate() {
        let i_f64 = i as f64;
        let angle = i_f64 * SIN_COS_DELTA_HI + i_f64 * SIN_COS_DELTA_LO;
        let mut sin_angle = angle.sin();
        let mut cos_angle = angle.cos();
        // Nulls are made exactly zero rather than epsilon, which buys a lot of
        // accuracy for results close to zero.
        if i == pi_index || i == pi_mul_2_index {
            sin_angle = 0.0;
        } else if i == pi_mul_0_5_index || i == pi_mul_1_5_index {
            cos_angle = 0.0;
        }
        *sin_slot = sin_angle;
        *cos_slot = cos_angle;
    }
    TrigTables { sin, cos }
});

static ASIN: LazyLock<AsinTables> = LazyLock::new(|| {
    let max_value_for_tabs = to_radians(73.0).sin();
    let delta = max_value_for_tabs / (ASIN_TABS_SIZE as f64 - 1.0);
    let indexer = 1.0 / delta;
    let mut asin = vec![0.0; ASIN_TABS_SIZE];
    let mut der1_div_f1 = vec![0.0; ASIN_TABS_SIZE];
    let mut der2_div_f2 = vec![0.0; ASIN_TABS_SIZE];
    let mut der3_div_f3 = vec![0.0; ASIN_TABS_SIZE];
    let mut der4_div_f4 = vec![0.0; ASIN_TABS_SIZE];
    for i in 0..ASIN_TABS_SIZE {
        let x = i as f64 * delta;
        asin[i] = x.asin();
        let one_minus_x_sq_inv = 1.0 / (1.0 - x * x);
        let one_minus_x_sq_inv0_5 = one_minus_x_sq_inv.sqrt();
        let one_minus_x_sq_inv1_5 = one_minus_x_sq_inv0_5 * one_minus_x_sq_inv;
        let one_minus_x_sq_inv2_5 = one_minus_x_sq_inv1_5 * one_minus_x_sq_inv;
        let one_minus_x_sq_inv3_5 = one_minus_x_sq_inv2_5 * one_minus_x_sq_inv;
        der1_div_f1[i] = one_minus_x_sq_inv0_5;
        der2_div_f2[i] = (x * one_minus_x_sq_inv1_5) * ONE_DIV_F2;
        der3_div_f3[i] = ((1.0 + 2.0 * x * x) * one_minus_x_sq_inv2_5) * ONE_DIV_F3;
        der4_div_f4[i] =
            ((5.0 + 2.0 * x * (2.0 + x * (5.0 - 2.0 * x))) * one_minus_x_sq_inv3_5) * ONE_DIV_F4;
    }
    AsinTables {
        max_value_for_tabs,
        delta,
        indexer,
        asin,
        der1_div_f1,
        der2_div_f2,
        der3_div_f3,
        der4_div_f4,
    }
});

/// Returns the Haversine distance in meters between two points given in
/// decimal degrees, Lucene's `SloppyMath.haversinMeters(double, double, double,
/// double)`.
///
/// The error is at most 40cm, and typically much smaller for short distances.
pub fn haversin_meters(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    haversin_meters_from_sort_key(haversin_sort_key(lat1, lon1, lat2, lon2))
}

/// Returns the Haversine distance in meters for a sort key produced by
/// [`haversin_sort_key`], Lucene's `SloppyMath.haversinMeters(double)`.
pub fn haversin_meters_from_sort_key(sort_key: f64) -> f64 {
    TO_METERS * 2.0 * asin(1.0_f64.min((sort_key * 0.5).sqrt()))
}

/// Returns a sort key for the distance between two points, Lucene's
/// `SloppyMath.haversinSortKey`.
///
/// The key is cheaper to compute than the distance in meters and orders the
/// same way, because [`haversin_meters_from_sort_key`] is monotonic in it.
pub fn haversin_sort_key(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let x1 = to_radians(lat1);
    let x2 = to_radians(lat2);
    let h1 = 1.0 - cos(x1 - x2);
    let h2 = 1.0 - cos(to_radians(lon1 - lon2));
    let h = h1 + cos(x1) * cos(x2) * h2;
    // The low three bits are cleared so that later rounding does not create
    // ties between distances that are meant to compare equal.
    f64::from_bits(h.to_bits() & 0xFFFF_FFFF_FFFF_FFF8)
}

/// Returns the trigonometric cosine of an angle, Lucene's `SloppyMath.cos`.
///
/// The error is around `1e-15`. `NaN` and infinities produce `NaN`.
pub fn cos(a: f64) -> f64 {
    let a = if a < 0.0 { -a } else { a };
    if a > SIN_COS_MAX_VALUE_FOR_INT_MODULO {
        return a.cos();
    }
    let index = (a * SIN_COS_INDEXER + 0.5) as i32;
    let delta = (a - f64::from(index) * SIN_COS_DELTA_HI) - f64::from(index) * SIN_COS_DELTA_LO;
    // The last table entry repeats the first, so it is ignored for the modulo.
    let index = (index & (SIN_COS_TABS_SIZE as i32 - 2)) as usize;
    let index_cos = TRIG.cos[index];
    let index_sin = TRIG.sin[index];
    index_cos
        + delta
            * (-index_sin
                + delta
                    * (-index_cos * ONE_DIV_F2
                        + delta * (index_sin * ONE_DIV_F3 + delta * index_cos * ONE_DIV_F4)))
}

/// Returns the arc sine of a value, Lucene's `SloppyMath.asin`.
///
/// The result is in `-pi/2 .. pi/2` with an error around `1e-7`. `NaN`, and
/// values whose absolute value is greater than `1`, produce `NaN`.
pub fn asin(a: f64) -> f64 {
    let (a, negate_result) = if a < 0.0 { (-a, true) } else { (a, false) };
    if a <= ASIN.max_value_for_tabs {
        let index = (a * ASIN.indexer + 0.5) as usize;
        let delta = a - index as f64 * ASIN.delta;
        let result = ASIN.asin[index]
            + delta
                * (ASIN.der1_div_f1[index]
                    + delta
                        * (ASIN.der2_div_f2[index]
                            + delta * (ASIN.der3_div_f3[index] + delta * ASIN.der4_div_f4[index])));
        if negate_result { -result } else { result }
    } else if a < 1.0 {
        // Values near one come from fdlibm rather than the table.
        let t = (1.0 - a) * 0.5;
        let p = t
            * (ASIN_PS0
                + t * (ASIN_PS1 + t * (ASIN_PS2 + t * (ASIN_PS3 + t * (ASIN_PS4 + t * ASIN_PS5)))));
        let q = 1.0 + t * (ASIN_QS1 + t * (ASIN_QS2 + t * (ASIN_QS3 + t * ASIN_QS4)));
        let s = t.sqrt();
        let z = s + s * (p / q);
        let result = ASIN_PIO2_HI - ((z + z) - ASIN_PIO2_LO);
        if negate_result { -result } else { result }
    } else if a == 1.0 {
        if negate_result { -PIO2 } else { PIO2 }
    } else {
        f64::NAN
    }
}

/// Returns the trigonometric sine of an angle, Lucene's `SloppyMath.sin`.
///
/// This is `cos(a - pi/2)`, so it is not exactly `0` at `0`; the error is
/// around `1e-12`.
pub fn sin(a: f64) -> f64 {
    cos(a - PIO2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haversin_matches_known_distances() {
        // London to Paris is roughly 344km.
        let meters = haversin_meters(51.5074, -0.1278, 48.8566, 2.3522);
        assert!((meters - 343_556.0).abs() < 2_000.0, "{meters}");
        // A point against itself is zero.
        assert_eq!(haversin_meters(10.0, 20.0, 10.0, 20.0), 0.0);
    }

    #[test]
    fn a_sort_key_orders_like_the_distance() {
        let near = haversin_sort_key(0.0, 0.0, 0.0, 1.0);
        let far = haversin_sort_key(0.0, 0.0, 0.0, 10.0);
        assert!(near < far);
        assert!(haversin_meters(0.0, 0.0, 0.0, 1.0) < haversin_meters(0.0, 0.0, 0.0, 10.0));
    }

    #[test]
    fn cosine_matches_the_trig_table() {
        assert_eq!(cos(0.0), 1.0);
        assert!(
            (cos(std::f64::consts::PI) + 1.0).abs() < 1e-9,
            "{}",
            cos(std::f64::consts::PI)
        );
        // Symmetric, because the argument is made positive first.
        assert_eq!(cos(-1.0), cos(1.0));
        // Large arguments fall back to the system cosine.
        let large = 1.0e18;
        assert_eq!(cos(large), large.cos());
    }

    #[test]
    fn arcsine_matches_the_reference_points() {
        assert_eq!(asin(1.0), std::f64::consts::FRAC_PI_2);
        assert_eq!(asin(-1.0), -std::f64::consts::FRAC_PI_2);
        assert!(asin(0.5).is_finite());
        assert!(asin(2.0).is_nan());
        assert!(asin(f64::NAN).is_nan());
    }

    #[test]
    fn sine_is_cosine_shifted() {
        assert_eq!(sin(0.0), cos(-PIO2));
    }

    #[test]
    fn degree_conversion_round_trips() {
        for degrees in [-180.0, -90.0, 0.0, 33.3, 90.0, 180.0] {
            assert!((to_degrees(to_radians(degrees)) - degrees).abs() < 1e-12);
        }
    }
}
