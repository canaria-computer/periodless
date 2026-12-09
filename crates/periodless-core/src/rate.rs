use core::fmt::{Display, Formatter, Result as FormatResult};

/// 割合の構築時に違反した不変条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateError {
    /// 分母が正でない。
    NonPositiveDenominator { denominator: i64 },
    /// 分子が負である。
    NegativeNumerator { numerator: i64 },
}

impl Display for RateError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        match self {
            RateError::NonPositiveDenominator { denominator } => {
                write!(
                    formatter,
                    "割合の分母 {denominator} は正でなければなりません"
                )
            }
            RateError::NegativeNumerator { numerator } => {
                write!(formatter, "割合の分子 {numerator} は負であってはなりません")
            }
        }
    }
}

impl core::error::Error for RateError {}

/// 割合。分子と分母の整数の比。
///
/// 浮動小数点は使わず、最大公約数で約分して保持する。分母は正、分子は0以上
/// である。約分して保持するため、値が等しい割合は等価であり、ハッシュも
/// 値によって一意に定まる。
///
/// # Examples
///
/// ```
/// use periodless_core::Rate;
///
/// let 見積率 = Rate::new(5, 100)?;
///
/// assert_eq!(見積率.numerator(), 1);
/// assert_eq!(見積率.denominator(), 20);
/// # Ok::<(), periodless_core::RateError>(())
/// ```
///
/// 分母に0や負の数を指定した構築は拒否する:
///
/// ```
/// use periodless_core::{Rate, RateError};
///
/// assert_eq!(
///     Rate::new(5, 0),
///     Err(RateError::NonPositiveDenominator { denominator: 0 })
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rate {
    numerator: i64,
    denominator: i64,
}

impl Rate {
    /// ゼロ（0/1）。
    pub const ZERO: Self = Self {
        numerator: 0,
        denominator: 1,
    };

    /// 分子と分母から割合を構築し、最大公約数で約分して保持する。
    ///
    /// # Errors
    ///
    /// 分母が正でない場合に [`RateError::NonPositiveDenominator`]、分子が負で
    /// ある場合に [`RateError::NegativeNumerator`] を返す。
    pub fn new(numerator: i64, denominator: i64) -> Result<Self, RateError> {
        if denominator <= 0 {
            return Err(RateError::NonPositiveDenominator { denominator });
        }

        if numerator < 0 {
            return Err(RateError::NegativeNumerator { numerator });
        }

        let divisor = greatest_common_divisor(numerator, denominator);

        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    /// 約分後の分子。
    pub fn numerator(&self) -> i64 {
        self.numerator
    }

    /// 約分後の分母。
    pub fn denominator(&self) -> i64 {
        self.denominator
    }

    /// ゼロである場合に `true`。
    pub(crate) fn is_zero(self) -> bool {
        self.numerator == 0
    }

    /// レコードハッシュの preimage に「分子 i64 BE || 分母 i64 BE」として書き出す。
    pub(crate) fn extend_preimage(self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.numerator.to_be_bytes());
        bytes.extend_from_slice(&self.denominator.to_be_bytes());
    }
}

fn greatest_common_divisor(mut left: i64, mut right: i64) -> i64 {
    while right != 0 {
        let remainder = left % right;

        left = right;
        right = remainder;
    }

    left
}

impl Display for Rate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        write!(formatter, "{}/{}", self.numerator, self.denominator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 見積率の保持() -> Result<(), RateError> {
        let 見積率 = Rate::new(5, 100)?;

        assert_eq!(見積率.numerator(), 1);
        assert_eq!(見積率.denominator(), 20);
        assert_eq!(見積率.to_string(), "1/20");

        Ok(())
    }

    #[test]
    fn 約分による等価() -> Result<(), RateError> {
        assert_eq!(Rate::new(2, 4)?, Rate::new(1, 2)?);
        assert_eq!(Rate::new(6, 100)?, Rate::new(3, 50)?);

        let 既約 = Rate::new(7, 13)?;

        assert_eq!(既約.numerator(), 7);
        assert_eq!(既約.denominator(), 13);

        Ok(())
    }

    #[test]
    fn ゼロは分母によらず等価である() -> Result<(), RateError> {
        let ゼロ = Rate::new(0, 5)?;

        assert_eq!(ゼロ, Rate::ZERO);
        assert_eq!(Rate::new(0, 7)?, Rate::new(0, 1)?);
        assert!(ゼロ.is_zero());
        assert!(!Rate::new(1, 2)?.is_zero());

        Ok(())
    }

    #[test]
    fn 分母ゼロ・負の数の拒否() {
        assert_eq!(
            Rate::new(5, 0),
            Err(RateError::NonPositiveDenominator { denominator: 0 })
        );
        assert_eq!(
            Rate::new(5, -100),
            Err(RateError::NonPositiveDenominator { denominator: -100 })
        );
        assert_eq!(
            Rate::new(-5, 100),
            Err(RateError::NegativeNumerator { numerator: -5 })
        );
        assert_eq!(
            Rate::new(i64::MIN, 1),
            Err(RateError::NegativeNumerator {
                numerator: i64::MIN
            })
        );
    }

    #[test]
    fn 最大値の分子でも約分できる() -> Result<(), RateError> {
        let 巨大な割合 = Rate::new(i64::MAX, i64::MAX)?;
        let 奇数の割合 = Rate::new(i64::MAX, 2)?;

        assert_eq!(巨大な割合, Rate::new(1, 1)?);
        assert_eq!(奇数の割合.numerator(), i64::MAX);
        assert_eq!(奇数の割合.denominator(), 2);

        Ok(())
    }
}
