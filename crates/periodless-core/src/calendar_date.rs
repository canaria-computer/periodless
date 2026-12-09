use core::fmt::{Display, Formatter, Result as FormatResult};

/// 暦日の構築時に違反した不変条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarDateError {
    /// 年・月・日の組合せが暦として存在しない。
    InvalidDate { year: i32, month: u8, day: u8 },
    /// 入力文字列を正準文字列 `YYYY-MM-DD` として解析できなかった。
    Unparsable,
}

impl Display for CalendarDateError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        match self {
            CalendarDateError::InvalidDate { year, month, day } => write!(
                formatter,
                "{year:04}-{month:02}-{day:02} は暦として存在しない日付です"
            ),
            CalendarDateError::Unparsable => {
                write!(formatter, "入力文字列を暦日として解析できません")
            }
        }
    }
}

impl core::error::Error for CalendarDateError {}

/// 暦日。時刻とタイムゾーンを持たない、暦上の日付。
///
/// 年は0000〜9999、月は1〜12、日はその月に実在する日（うるう年に従う）で
/// ある。正準文字列は `YYYY-MM-DD`（年4桁・月日2桁）であり、解析は正準形
/// のみを受理する。システムは時計を持たないため、値は入力として与えられた
/// 日付のみから決まる。日付としての前後関係と同一性は暦の日付に従う。
///
/// # Examples
///
/// ```
/// use periodless_core::CalendarDate;
///
/// let 期末日 = CalendarDate::new(2026, 12, 31)?;
///
/// assert_eq!(期末日.canonical_string(), "2026-12-31");
/// assert_eq!(期末日.year(), 2026);
/// assert_eq!(期末日.month(), 12);
/// assert_eq!(期末日.day(), 31);
/// # Ok::<(), periodless_core::CalendarDateError>(())
/// ```
///
/// 暦として存在しない日付はパニックせず拒否する:
///
/// ```
/// use periodless_core::{CalendarDate, CalendarDateError};
///
/// assert_eq!(
///     CalendarDate::new(2026, 2, 29),
///     Err(CalendarDateError::InvalidDate {
///         year: 2026,
///         month: 2,
///         day: 29
///     })
/// );
/// ```
///
/// 正準文字列から構築する:
///
/// ```
/// use periodless_core::CalendarDate;
///
/// let 起算日 = CalendarDate::parse("2026-07-10")?;
///
/// assert_eq!(起算日, CalendarDate::new(2026, 7, 10)?);
/// assert_eq!(CalendarDate::parse("2026-7-10").is_err(), true);
/// # Ok::<(), periodless_core::CalendarDateError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate {
    year: u16,
    month: u8,
    day: u8,
}

impl CalendarDate {
    /// 年・月・日から暦日を構築する。
    ///
    /// # Errors
    ///
    /// 年が0000〜9999の範囲外であるか、月が1〜12の範囲外であるか、日がその月に
    /// 実在しない場合に [`CalendarDateError::InvalidDate`] を返す。
    pub fn new(year: i32, month: u8, day: u8) -> Result<Self, CalendarDateError> {
        let in_range = (YEAR_MIN..=YEAR_MAX).contains(&year)
            && (1..=12).contains(&month)
            && (1..=days_in_month(year, month)).contains(&day);

        if !in_range {
            return Err(CalendarDateError::InvalidDate { year, month, day });
        }

        let year =
            u16::try_from(year).map_err(|_| CalendarDateError::InvalidDate { year, month, day })?;

        Ok(Self { year, month, day })
    }

    /// 正準文字列 `YYYY-MM-DD` から暦日を構築する。正準形以外は受理しない。
    ///
    /// # Errors
    ///
    /// 文字列が正準文字列でない場合に [`CalendarDateError::Unparsable`] を返す。
    /// 正準文字列だが暦として存在しない日付を表す場合には
    /// [`CalendarDateError::InvalidDate`] を返す。
    pub fn parse(text: &str) -> Result<Self, CalendarDateError> {
        let bytes = text.as_bytes();

        let (year, rest) = bytes
            .split_first_chunk::<4>()
            .ok_or(CalendarDateError::Unparsable)?;
        let (first_dash, rest) = rest.split_first().ok_or(CalendarDateError::Unparsable)?;
        let (month, rest) = rest
            .split_first_chunk::<2>()
            .ok_or(CalendarDateError::Unparsable)?;
        let (second_dash, rest) = rest.split_first().ok_or(CalendarDateError::Unparsable)?;
        let (day, rest) = rest
            .split_first_chunk::<2>()
            .ok_or(CalendarDateError::Unparsable)?;

        if first_dash != &b'-' || second_dash != &b'-' || !rest.is_empty() {
            return Err(CalendarDateError::Unparsable);
        }

        let year = i32::try_from(parse_digits(year).ok_or(CalendarDateError::Unparsable)?)
            .map_err(|_| CalendarDateError::Unparsable)?;
        let month = u8::try_from(parse_digits(month).ok_or(CalendarDateError::Unparsable)?)
            .map_err(|_| CalendarDateError::Unparsable)?;
        let day = u8::try_from(parse_digits(day).ok_or(CalendarDateError::Unparsable)?)
            .map_err(|_| CalendarDateError::Unparsable)?;

        Self::new(year, month, day)
    }

    /// 年（0000〜9999）。
    pub fn year(&self) -> i32 {
        i32::from(self.year)
    }

    /// 月（1〜12）。
    pub fn month(&self) -> u8 {
        self.month
    }

    /// 日（1〜31、月ごとの上限は異なる）。
    pub fn day(&self) -> u8 {
        self.day
    }

    /// 正準文字列 `YYYY-MM-DD`。
    pub fn canonical_string(&self) -> String {
        let (year, month, day) = (self.year, self.month, self.day);

        format!("{year:04}-{month:02}-{day:02}")
    }

    /// レコードハッシュの preimage
    /// に「年 u16 BE || 月 u8 || 日 u8」の4バイトとして書き出す。
    pub(crate) fn extend_preimage(self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.year.to_be_bytes());
        bytes.push(self.month);
        bytes.push(self.day);
    }
}

const YEAR_MIN: i32 = 0;
const YEAR_MAX: i32 = 9999;

fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn parse_digits(bytes: &[u8]) -> Option<u32> {
    bytes.iter().try_fold(0u32, |value, byte| {
        let digit = u32::from(byte.checked_sub(b'0')?);

        if digit > 9 {
            return None;
        }

        value.checked_mul(10)?.checked_add(digit)
    })
}

impl Display for CalendarDate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        formatter.write_str(&self.canonical_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn うるう日の受理() -> Result<(), CalendarDateError> {
        let うるう日 = CalendarDate::new(2024, 2, 29)?;

        assert_eq!(うるう日.canonical_string(), "2024-02-29");
        assert!(CalendarDate::new(2000, 2, 29).is_ok());
        assert!(CalendarDate::new(1900, 2, 29).is_err());

        Ok(())
    }

    #[test]
    fn 存在しない日付の拒否() {
        let 無効な日付 = [
            (2026, 2, 29),
            (2026, 4, 31),
            (2026, 13, 1),
            (2026, 0, 1),
            (2026, 1, 0),
            (2026, 12, 32),
            (10_000, 1, 1),
            (-1, 1, 1),
        ];

        for (year, month, day) in 無効な日付 {
            assert_eq!(
                CalendarDate::new(year, month, day),
                Err(CalendarDateError::InvalidDate { year, month, day }),
                "{year:04}-{month:02}-{day:02}"
            );
        }
    }

    #[test]
    fn 暦日の前後関係() -> Result<(), CalendarDateError> {
        let 大晦日 = CalendarDate::new(2026, 12, 31)?;
        let 元日 = CalendarDate::new(2027, 1, 1)?;

        assert!(大晦日 < 元日);
        assert_eq!(大晦日, 大晦日);
        assert_eq!(元日, 元日);
        assert_ne!(大晦日, 元日);

        Ok(())
    }

    #[test]
    fn 正準文字列からの構築() -> Result<(), CalendarDateError> {
        let 二月一日 = CalendarDate::parse("2026-02-01")?;

        assert_eq!(二月一日, CalendarDate::new(2026, 2, 1)?);
        assert_eq!(二月一日.canonical_string(), "2026-02-01");
        assert_eq!(
            CalendarDate::parse("0000-01-01")?,
            CalendarDate::new(0, 1, 1)?
        );
        assert_eq!(
            CalendarDate::parse("9999-12-31")?,
            CalendarDate::new(9999, 12, 31)?
        );

        Ok(())
    }

    #[test]
    fn 正準形でない文字列の拒否() {
        let 正準形でない文字列 = [
            "2026-2-1",
            "2026/02/01",
            "2026-02-01 ",
            " 2026-02-01",
            "2026-02-01T00:00:00Z",
            "02026-02-01",
            "2026-002-01",
            "2026-02-01\n",
            "2026-0a-01",
            "",
        ];

        for 文字列 in 正準形でない文字列 {
            assert_eq!(
                CalendarDate::parse(文字列),
                Err(CalendarDateError::Unparsable),
                "{文字列:?}"
            );
        }
    }

    #[test]
    fn 正準形だが存在しない日付の文字列の拒否() {
        assert_eq!(
            CalendarDate::parse("2026-02-29"),
            Err(CalendarDateError::InvalidDate {
                year: 2026,
                month: 2,
                day: 29
            })
        );
    }

    #[test]
    fn 表示は正準文字列である() -> Result<(), CalendarDateError> {
        let 期末日 = CalendarDate::new(2026, 12, 31)?;

        assert_eq!(期末日.to_string(), "2026-12-31");

        Ok(())
    }
}
