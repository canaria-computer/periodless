use core::fmt::{Display, Formatter, Result as FormatResult};

/// 仕訳帳記述の構文違反の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneralJournalSyntaxViolation {
    /// 取引開始行・明細行・日時表記のいずれかが構文を満たさない。
    MalformedJournal,
    /// 取引に明細が一件も含まれない。
    MissingDetail,
    /// 最初の取引で年・月・日のいずれかが省略されている。
    IncompleteFirstDate,
}

/// 仕訳帳記述の構文違反。違反箇所の位置と種別を保持する。
///
/// # Examples
///
/// ```
/// use periodless_journal_dsl::{GeneralJournalDescription, GeneralJournalSyntaxViolation};
///
/// let reported = GeneralJournalDescription::parse("02-02 消耗品費 2,000 / 現金 2,000\n")
///     .err()
///     .map(|error| error.violation());
///
/// assert_eq!(reported, Some(GeneralJournalSyntaxViolation::IncompleteFirstDate));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralJournalSyntaxError {
    line: usize,
    column: usize,
    violation: GeneralJournalSyntaxViolation,
}

impl GeneralJournalSyntaxError {
    pub(crate) fn new(
        line: usize,
        column: usize,
        violation: GeneralJournalSyntaxViolation,
    ) -> Self {
        Self {
            line,
            column,
            violation,
        }
    }

    /// 違反箇所の行番号（1始まり）。
    pub fn line(&self) -> usize {
        self.line
    }

    /// 違反箇所の列番号（1始まり）。
    pub fn column(&self) -> usize {
        self.column
    }

    /// 違反の種別。
    pub fn violation(&self) -> GeneralJournalSyntaxViolation {
        self.violation
    }
}

impl Display for GeneralJournalSyntaxError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        let violation = match self.violation {
            GeneralJournalSyntaxViolation::MalformedJournal => "仕訳帳の構文が不正です",
            GeneralJournalSyntaxViolation::MissingDetail => "明細が一件も存在しません",
            GeneralJournalSyntaxViolation::IncompleteFirstDate => {
                "最初の取引では年月日を省略できません"
            }
        };

        write!(formatter, "{}行{}列: {}", self.line, self.column, violation)
    }
}

impl core::error::Error for GeneralJournalSyntaxError {}
