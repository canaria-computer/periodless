use crate::general_journal_error::{GeneralJournalSyntaxError, GeneralJournalSyntaxViolation};
use core::fmt::{Display, Formatter, Result as FormatResult};

/// 入力に現れた日時表記。省略段階と元の文字列を保持する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateTimeNotation {
    original: String,
    date: DateNotation,
    time: Option<String>,
    line: usize,
    column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DateNotation {
    Full { year: u16, month: u8, day: u8 },
    MonthDay { month: u8, day: u8 },
    DayOnly { day: u8 },
    AllOmitted,
}

impl DateTimeNotation {
    pub(crate) fn from_parts(
        original: &str,
        date_text: &str,
        time_text: Option<&str>,
        line: usize,
        column: usize,
    ) -> Result<Self, GeneralJournalSyntaxError> {
        Ok(Self {
            original: original.to_owned(),
            date: parse_date(date_text, line, column)?,
            time: time_text.map(str::to_owned),
            line,
            column,
        })
    }

    /// 入力に現れた日時表記の文字列。
    pub fn original(&self) -> &str {
        &self.original
    }

    pub(crate) fn resolve(
        &self,
        previous: Option<&ResolvedDateTime>,
    ) -> Result<ResolvedDateTime, GeneralJournalSyntaxError> {
        let (year, month, day) = match self.date {
            DateNotation::Full { year, month, day } => (year, month, day),
            DateNotation::MonthDay { month, day } => {
                let previous = self.previous(previous)?;
                (previous.year, month, day)
            }
            DateNotation::DayOnly { day } => {
                let previous = self.previous(previous)?;
                (previous.year, previous.month, day)
            }
            DateNotation::AllOmitted => {
                let previous = self.previous(previous)?;
                (previous.year, previous.month, previous.day)
            }
        };

        let (hour, minute, second, fraction) = match self.time.as_deref() {
            Some(raw) => parse_time(raw, self.line, self.column)?,
            None => (0, 0, 0, String::new()),
        };

        Ok(ResolvedDateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
            fraction,
        })
    }

    fn previous<'a>(
        &self,
        previous: Option<&'a ResolvedDateTime>,
    ) -> Result<&'a ResolvedDateTime, GeneralJournalSyntaxError> {
        previous.ok_or_else(|| {
            GeneralJournalSyntaxError::new(
                self.line,
                self.column,
                GeneralJournalSyntaxViolation::IncompleteFirstDate,
            )
        })
    }
}

/// 省略を解決した日時。月・年の繰り上げは行わず、時刻は継承しない。
///
/// 小数部は入力された桁のまま文字列として保持する。整数への変換やミリ秒への
/// 正規化は意味検証側の責務とする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDateTime {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    fraction: String,
}

impl ResolvedDateTime {
    /// 年（4桁の値）。
    pub fn year(&self) -> u16 {
        self.year
    }

    /// 月。
    pub fn month(&self) -> u8 {
        self.month
    }

    /// 日。
    pub fn day(&self) -> u8 {
        self.day
    }

    /// 時。
    pub fn hour(&self) -> u8 {
        self.hour
    }

    /// 分。
    pub fn minute(&self) -> u8 {
        self.minute
    }

    /// 秒。
    pub fn second(&self) -> u8 {
        self.second
    }

    /// 小数秒の数字列。小数部が省略された場合は空文字列。
    pub fn fraction(&self) -> &str {
        &self.fraction
    }
}

impl Display for ResolvedDateTime {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        write!(
            formatter,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )?;

        if !self.fraction.is_empty() {
            write!(formatter, ".{}", self.fraction)?;
        }

        Ok(())
    }
}

fn malformed(line: usize, column: usize) -> GeneralJournalSyntaxError {
    GeneralJournalSyntaxError::new(
        line,
        column,
        GeneralJournalSyntaxViolation::MalformedJournal,
    )
}

fn parse_date(
    text: &str,
    line: usize,
    column: usize,
) -> Result<DateNotation, GeneralJournalSyntaxError> {
    if text
        .strip_prefix("-----")
        .is_some_and(|rest| rest.is_empty())
    {
        return Ok(DateNotation::AllOmitted);
    }

    if let Some(rest) = text.strip_prefix("---") {
        return Ok(DateNotation::DayOnly {
            day: parse_u8(rest, line, column)?,
        });
    }

    let mut parts = text.split('-');
    let first = parts.next().ok_or_else(|| malformed(line, column))?;
    let second = parts.next().ok_or_else(|| malformed(line, column))?;
    let third = parts.next();

    if parts.next().is_some() {
        return Err(malformed(line, column));
    }

    match third {
        Some(day_text) => {
            let year = parse_u16(first, line, column)?;
            Ok(DateNotation::Full {
                year,
                month: parse_u8(second, line, column)?,
                day: parse_u8(day_text, line, column)?,
            })
        }
        None => Ok(DateNotation::MonthDay {
            month: parse_u8(first, line, column)?,
            day: parse_u8(second, line, column)?,
        }),
    }
}

fn parse_time(
    text: &str,
    line: usize,
    column: usize,
) -> Result<(u8, u8, u8, String), GeneralJournalSyntaxError> {
    let mut fields = text.split(':');
    let hour = parse_next_u8(&mut fields, line, column)?;
    let minute = parse_next_u8(&mut fields, line, column)?;

    let (second, fraction) = match fields.next() {
        Some(rest) => {
            let mut subfields = rest.split('.');
            let second = parse_next_u8(&mut subfields, line, column)?;
            let fraction = subfields.next().unwrap_or("").to_owned();

            if subfields.next().is_some() {
                return Err(malformed(line, column));
            }

            (second, fraction)
        }
        None => (0, String::new()),
    };

    if fields.next().is_some() {
        return Err(malformed(line, column));
    }

    Ok((hour, minute, second, fraction))
}

fn parse_next_u8<'a>(
    fields: &mut impl Iterator<Item = &'a str>,
    line: usize,
    column: usize,
) -> Result<u8, GeneralJournalSyntaxError> {
    let text = fields.next().ok_or_else(|| malformed(line, column))?;
    parse_u8(text, line, column)
}

fn parse_u8(text: &str, line: usize, column: usize) -> Result<u8, GeneralJournalSyntaxError> {
    let value = parse_u16(text, line, column)?;
    u8::try_from(value).map_err(|_| malformed(line, column))
}

fn parse_u16(text: &str, line: usize, column: usize) -> Result<u16, GeneralJournalSyntaxError> {
    text.parse::<u16>().map_err(|_| malformed(line, column))
}
