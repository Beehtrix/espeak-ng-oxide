use num_traits::{Bounded, NumCast, ToPrimitive, Zero};

/// Converts `x` to `T`, clamping to the range of `T` and mapping NaN to zero.
///
/// Matches the result of a Rust `as` cast from a float to an integer.
pub(crate) fn sat<S, T>(x: S) -> T
where
    S: ToPrimitive + PartialOrd + Zero + Copy,
    T: NumCast + Bounded + Zero,
{
    T::from(x).unwrap_or_else(|| match x.partial_cmp(&S::zero()) {
        Some(std::cmp::Ordering::Less) => T::min_value(),
        Some(_) => T::max_value(),
        None => T::zero(),
    })
}

fn wide<S: ToPrimitive>(x: S) -> i128 {
    x.to_i128()
        .or_else(|| x.to_u128().map(|u| i128::from_le_bytes(u.to_le_bytes())))
        .unwrap_or(0)
}

/// Keeps the low 8 bits of an integer, like a C `unsigned char` conversion.
pub(crate) fn wrap_u8<S: ToPrimitive>(x: S) -> u8 {
    let [a, ..] = wide(x).to_le_bytes();
    a
}

/// Keeps the low 8 bits of an integer as a signed value, like a C `char` conversion.
pub(crate) fn wrap_i8<S: ToPrimitive>(x: S) -> i8 {
    i8::from_le_bytes([wrap_u8(x)])
}

/// Keeps the low 16 bits of an integer, like a C `unsigned short` conversion.
pub(crate) fn wrap_u16<S: ToPrimitive>(x: S) -> u16 {
    let [a, b, ..] = wide(x).to_le_bytes();
    u16::from_le_bytes([a, b])
}

/// Keeps the low 16 bits of an integer as a signed value, like a C `short` conversion.
pub(crate) fn wrap_i16<S: ToPrimitive>(x: S) -> i16 {
    let [a, b, ..] = wide(x).to_le_bytes();
    i16::from_le_bytes([a, b])
}

/// Keeps the low 32 bits of an integer, like a C `unsigned int` conversion.
pub(crate) fn wrap_u32<S: ToPrimitive>(x: S) -> u32 {
    let [a, b, c, d, ..] = wide(x).to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

/// Keeps the low 32 bits of an integer as a signed value, like a C `int` conversion.
pub(crate) fn wrap_i32<S: ToPrimitive>(x: S) -> i32 {
    let [a, b, c, d, ..] = wide(x).to_le_bytes();
    i32::from_le_bytes([a, b, c, d])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sat_clamps_floats_to_the_target_range() {
        assert_eq!(sat::<f64, i32>(1e20), i32::MAX);
        assert_eq!(sat::<f64, i32>(-1e20), i32::MIN);
        assert_eq!(sat::<f64, i32>(f64::NAN), 0);
        assert_eq!(sat::<f64, u32>(-3.5), 0);
        assert_eq!(sat::<f64, i32>(-3.9), -3);
        assert_eq!(sat::<f64, i64>(f64::INFINITY), i64::MAX);
    }

    #[test]
    fn sat_clamps_integers_to_the_target_range() {
        assert_eq!(sat::<i64, i32>(i64::MAX), i32::MAX);
        assert_eq!(sat::<i64, u32>(-5), 0);
        assert_eq!(sat::<usize, u8>(300), 255);
    }

    #[test]
    fn wrap_keeps_the_low_bits() {
        assert_eq!(wrap_i16(0x1_8000_i32), i16::MIN);
        assert_eq!(wrap_i16(-1_i32), -1);
        assert_eq!(wrap_u8(0x1ff_u32), 0xff);
        assert_eq!(wrap_i8(0x80_i32), i8::MIN);
        assert_eq!(wrap_u16(-1_i32), u16::MAX);
        assert_eq!(wrap_u32(-1_i64), u32::MAX);
        assert_eq!(wrap_i32(0x1_0000_0001_i64), 1);
        assert_eq!(wrap_u32(u64::MAX), u32::MAX);
        assert_eq!(wrap_u8(0x8080_u32), 0x80);
        assert_eq!(wrap_u8(449_i32), 193);
    }

    #[test]
    fn wrap_keeps_the_low_bits_of_a_u128_above_i128_max() {
        assert_eq!(wrap_u8(u128::MAX), 0xff);
        assert_eq!(wrap_u32(u128::MAX - 1), u32::MAX - 1);
    }

    #[test]
    fn sat_truncates_toward_zero() {
        assert_eq!(sat::<f64, i32>(256.780_49), 256);
        assert_eq!(sat::<f64, i32>(-256.780_49), -256);
    }
}
