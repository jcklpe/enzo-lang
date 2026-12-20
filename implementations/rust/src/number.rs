use std::{borrow::Cow, cmp::Ordering, fmt, rc::Rc, str::FromStr};

use num_bigint::{BigInt, ParseBigIntError};
use num_rational::BigRational;
use num_traits::{FromPrimitive, Signed, ToPrimitive};

#[derive(Clone, Debug)]
pub(crate) enum Integer {
    Small(i128),
    Large(Rc<BigInt>),
}

#[derive(Clone, Copy)]
pub(crate) enum Operation {
    Add,
    Subtract,
    Multiply,
    Modulo,
}

impl Integer {
    fn from_big(value: BigInt) -> Self {
        value
            .to_i128()
            .map_or_else(|| Self::Large(Rc::new(value)), Self::Small)
    }

    fn as_big(&self) -> Cow<'_, BigInt> {
        match self {
            Self::Small(value) => Cow::Owned(BigInt::from(*value)),
            Self::Large(value) => Cow::Borrowed(value),
        }
    }

    pub fn negate(&self) -> Self {
        match self {
            Self::Small(value) if *value != i128::MIN => Self::Small(-value),
            _ => Self::from_big(-self.as_big().as_ref()),
        }
    }

    pub fn is_zero(&self) -> bool {
        matches!(self, Self::Small(0))
    }

    pub fn to_usize(&self) -> Option<usize> {
        match self {
            Self::Small(value) => (*value).try_into().ok(),
            Self::Large(_) => None,
        }
    }

    pub fn to_decimal(&self) -> Option<f64> {
        match self {
            Self::Small(value) => Some(*value as f64),
            Self::Large(value) => value.to_f64().filter(|number| number.is_finite()),
        }
    }

    pub fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Small(a), Self::Small(b)) => a.cmp(b),
            _ => self.as_big().cmp(&other.as_big()),
        }
    }

    pub fn compare_decimal(&self, other: f64) -> Option<Ordering> {
        if other.is_nan() {
            return None;
        }
        if other.is_infinite() {
            return Some(if other.is_sign_positive() {
                Ordering::Less
            } else {
                Ordering::Greater
            });
        }
        if let Self::Small(value) = self
            && value.unsigned_abs() <= (1 << f64::MANTISSA_DIGITS)
        {
            return (*value as f64).partial_cmp(&other);
        }
        let truncated = BigInt::from_f64(other.trunc()).expect("finite decimal");
        Some(self.as_big().as_ref().cmp(&truncated).then_with(|| {
            if other.fract() > 0.0 {
                Ordering::Less
            } else if other.fract() < 0.0 {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        }))
    }

    pub fn operate(&self, op: Operation, other: &Self) -> Self {
        if let (Self::Small(a), Self::Small(b)) = (self, other) {
            let value = match op {
                Operation::Add => a.checked_add(*b),
                Operation::Subtract => a.checked_sub(*b),
                Operation::Multiply => a.checked_mul(*b),
                Operation::Modulo if *b == -1 => Some(0),
                Operation::Modulo => a.checked_rem_euclid(*b),
            };
            if let Some(value) = value {
                return Self::Small(value);
            }
        }
        let a = self.as_big();
        let b = other.as_big();
        let value = match op {
            Operation::Add => a.as_ref() + b.as_ref(),
            Operation::Subtract => a.as_ref() - b.as_ref(),
            Operation::Multiply => a.as_ref() * b.as_ref(),
            Operation::Modulo => {
                let remainder = a.as_ref() % b.as_ref();
                if remainder.is_negative() {
                    remainder + b.abs()
                } else {
                    remainder
                }
            }
        };
        Self::from_big(value)
    }

    pub fn quotient(&self, other: &Self) -> Option<f64> {
        if let (Self::Small(a), Self::Small(b)) = (self, other)
            && a.unsigned_abs() <= (1 << f64::MANTISSA_DIGITS)
            && b.unsigned_abs() <= (1 << f64::MANTISSA_DIGITS)
        {
            return Some(*a as f64 / *b as f64);
        }
        BigRational::new_raw(self.as_big().into_owned(), other.as_big().into_owned())
            .to_f64()
            .filter(|number| number.is_finite())
    }
}

impl FromStr for Integer {
    type Err = ParseBigIntError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        match source.parse::<i128>() {
            Ok(value) => Ok(Self::Small(value)),
            Err(_) => source.parse::<BigInt>().map(Self::from_big),
        }
    }
}

impl fmt::Display for Integer {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Small(value) => value.fmt(output),
            Self::Large(value) => value.fmt(output),
        }
    }
}

pub(crate) fn format_decimal(value: f64, output: &mut fmt::Formatter<'_>) -> fmt::Result {
    let representation = format!("{value:?}");
    if let Some((mantissa, exponent)) = representation.split_once('e') {
        let exponent: i32 = exponent.parse().expect("decimal debug exponent");
        write!(output, "{mantissa}e{exponent:+03}")
    } else {
        output.write_str(&representation.to_ascii_lowercase())
    }
}
