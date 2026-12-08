//! WebAssemblyバインディングからTypeScriptへ報告するエラーの表現。
//!
//! ドメインのエラー型を、TypeScriptの判別可能なユニオンとして表現できる
//! 構造へ詰め替える。すべてのバリアントは構造体バリアントであり、`kind`タグ
//! による判別を可能にする。

use serde::Serialize;
use tsify::Tsify;

use periodless_core::{
    AccountIdError, AmountError, GeneralLedgerError, LedgerError, MemoError, NormalizationError,
    ValidationError, ValidationWarning,
};
use periodless_journal_dsl::{AmountOverflow, SyntaxError, SyntaxViolation};

/// 構文違反の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum ViolationType {
    /// 明細行が `借方明細 / 貸方明細`、`借方明細 /`、`/ 貸方明細`
    /// のいずれの形も満たさない。
    MalformedDetailLine,
    /// 入力が空白のみの行で構成され、明細を一件も含まない。
    MissingDetail,
}

impl From<SyntaxViolation> for ViolationType {
    fn from(violation: SyntaxViolation) -> Self {
        match violation {
            SyntaxViolation::MalformedDetailLine => Self::MalformedDetailLine,
            SyntaxViolation::MissingDetail => Self::MissingDetail,
        }
    }
}

/// 金額の構築または算術に違反した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum AmountErrorReason {
    /// 金額が負である。
    Negative,
    /// 算術の結果が符号付き64bit整数の範囲を超えた。
    Overflow,
}

/// 勘定科目IDの構築または解析に違反した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum AccountIdErrorReason {
    /// 勘定区分が定義済みの区分ではない。
    UndefinedCategory,
    /// 将来予約ビットが非ゼロである。
    ReservedBitsSet,
    /// 十六進表記として解析できない。
    InvalidHexFormat,
}

/// 日時の正規化に違反した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum DatetimeErrorReason {
    /// 入力日時をRFC3339として解析できなかった。
    Unparsable,
    /// 切り上げの結果が暦として表現できない。
    InvalidCalendar,
    /// 秒として60（うるう秒）が与えられた。
    LeapSecondUnsupported,
    /// 切り上げの結果が年4桁の範囲を超えた。
    YearOutOfRange,
}

/// 適用通信欄の構築に違反した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum MemoErrorReason {
    /// 通信欄が空の文字列である。
    Empty,
}

/// 台帳への追記または検証に違反した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum LedgerErrorReason {
    /// コミット日時が直近のレコードより前である。
    CommitTimeRegression,
    /// ハッシュチェーンが壊れている。
    BrokenChain,
    /// 明細列が正規化順でない。
    LinesNotNormalized,
}

/// 総勘定元帳の生成に違反した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum GeneralLedgerErrorReason {
    /// 走査残高または合計の算出が符号付き64bit整数の範囲を超えた。
    BalanceOverflow,
}

/// 仕訳の検証で検出された違反（記録を拒否する）。
///
/// ドメインの [`periodless_core::ValidationError`] の一対一の表現である。
/// 勘定科目IDは十六進表記の文字列、金額は1銭単位の数値で報告する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ValidationViolation {
    /// 取引日時が未設定である。
    MissingTransactionAt {},
    /// コミット日時が未設定である。
    MissingCommittedAt {},
    /// 省略行より前に、両側の明細を持つ行が存在しない。
    OmissionWithoutLeadingCompleteLine { line: usize },
    /// 借方の明細の中に同一の勘定科目が2回出現する。
    DuplicateAccountWithinDebit { account_id: String },
    /// 貸方の明細の中に同一の勘定科目が2回出現する。
    DuplicateAccountWithinCredit { account_id: String },
    /// 借方と貸方の明細列が完全に一致する（自己取引）。
    SelfTransaction {},
    /// 借方合計と貸方合計が一致しない。
    BalanceMismatch {
        debit_total_sen: i64,
        credit_total_sen: i64,
    },
    /// 合計金額が0である。
    ZeroTotal {},
    /// 合計金額が符号付き64bit整数の最大値を超える。
    TotalOverflow {},
    /// 金額が負である。
    NegativeAmount {},
    /// 桁区切り文字（`_`・`'`・`.`・`,`）が連続して現れる。
    ConsecutiveSeparators { amount_expression: String },
    /// 桁区切り文字以外の印字可能ASCII文字が金額表現に含まれる。
    NonCanonicalSeparator {
        amount_expression: String,
        character: String,
    },
    /// 金額表現が基数プレフィックス表記（`0b`・`0x`・`0o` 等）と混同される。
    RadixPrefixedAmount { amount_expression: String },
}

impl TryFrom<&ValidationError> for ValidationViolation {
    type Error = PeriodlessError;

    fn try_from(error: &ValidationError) -> Result<Self, Self::Error> {
        let violation = match error {
            ValidationError::MissingTransactionAt => Self::MissingTransactionAt {},
            ValidationError::MissingCommittedAt => Self::MissingCommittedAt {},
            ValidationError::OmissionWithoutLeadingCompleteLine { line } => {
                Self::OmissionWithoutLeadingCompleteLine { line: *line }
            }
            ValidationError::DuplicateAccountWithinDebit { account_id } => {
                Self::DuplicateAccountWithinDebit {
                    account_id: account_id_display(account_id),
                }
            }
            ValidationError::DuplicateAccountWithinCredit { account_id } => {
                Self::DuplicateAccountWithinCredit {
                    account_id: account_id_display(account_id),
                }
            }
            ValidationError::SelfTransaction => Self::SelfTransaction {},
            ValidationError::BalanceMismatch {
                debit_total,
                credit_total,
            } => Self::BalanceMismatch {
                debit_total_sen: safe_sen(debit_total.as_sen())?,
                credit_total_sen: safe_sen(credit_total.as_sen())?,
            },
            ValidationError::ZeroTotal => Self::ZeroTotal {},
            ValidationError::TotalOverflow => Self::TotalOverflow {},
            ValidationError::NegativeAmount => Self::NegativeAmount {},
            ValidationError::ConsecutiveSeparators { amount_expression } => {
                Self::ConsecutiveSeparators {
                    amount_expression: amount_expression.clone(),
                }
            }
            ValidationError::NonCanonicalSeparator {
                amount_expression,
                character,
            } => Self::NonCanonicalSeparator {
                amount_expression: amount_expression.clone(),
                character: character.to_string(),
            },
            ValidationError::RadixPrefixedAmount { amount_expression } => {
                Self::RadixPrefixedAmount {
                    amount_expression: amount_expression.clone(),
                }
            }
        };

        Ok(violation)
    }
}

/// 仕訳の検証で検出された警告（記録は受理し、呼び出し元へ通知する）。
///
/// ドメインの [`periodless_core::ValidationWarning`] の一対一の表現である。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ValidationWarningDto {
    /// 金額の直前にある勘定科目名の末尾が数字である。
    AccountNameEndsWithDigit { account_name: String },
    /// 合計金額が2^40円を超える（誤入力の可能性）。
    LargeTotal { total_sen: i64 },
    /// 金額表現が0埋めされている（外部インターフェースが8進数と解釈する恐れ）。
    ZeroPaddedAmount { amount_expression: String },
}

impl TryFrom<&ValidationWarning> for ValidationWarningDto {
    type Error = PeriodlessError;

    fn try_from(warning: &ValidationWarning) -> Result<Self, Self::Error> {
        let warning = match warning {
            ValidationWarning::AccountNameEndsWithDigit { account_name } => {
                Self::AccountNameEndsWithDigit {
                    account_name: account_name.clone(),
                }
            }
            ValidationWarning::LargeTotal { total } => Self::LargeTotal {
                total_sen: safe_sen(total.as_sen())?,
            },
            ValidationWarning::ZeroPaddedAmount { amount_expression } => Self::ZeroPaddedAmount {
                amount_expression: amount_expression.clone(),
            },
        };

        Ok(warning)
    }
}

/// バインディングからTypeScriptへ報告するエラー。
///
/// `type`タグ付きの判別可能なユニオンとして生成され、成功値と同じ
/// アウトカム型の`failure`バリアントに格納される。ドメインのエラーは
/// この型へ詰め替えて報告し、呼び出し側は例外ではなくユニオンの網羅
/// チェックで処理する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PeriodlessError {
    /// 仕訳DSLの構文違反。
    Syntax {
        line: usize,
        column: usize,
        violation: ViolationType,
    },
    /// 仕訳DSLまたは仕訳の検証違反。
    Validation { errors: Vec<ValidationViolation> },
    /// 金額の構築または算術の違反。
    Amount {
        reason: AmountErrorReason,
        sen: Option<i64>,
    },
    /// 勘定科目IDの構築または解析の違反。
    AccountId {
        reason: AccountIdErrorReason,
        category: Option<u8>,
    },
    /// 日時の正規化の違反。
    Datetime {
        reason: DatetimeErrorReason,
        year: Option<i32>,
    },
    /// 適用通信欄の違反。
    Memo { reason: MemoErrorReason },
    /// 台帳への追記または検証の違反。
    Ledger {
        reason: LedgerErrorReason,
        index: Option<usize>,
    },
    /// 総勘定元帳の生成の違反。
    GeneralLedger { reason: GeneralLedgerErrorReason },
    /// DSLの金額表現が符号付き64bit整数の範囲を超えた。
    AmountOverflow { amount_expression: String },
    /// JavaScriptから渡された入力が期待する構造を持たない。
    Input { message: String },
    /// 数値がJavaScriptの安全な整数範囲を超えており、正確に表現できない。
    NumberOutOfRange { message: String },
}

impl PeriodlessError {
    /// JavaScriptの安全な整数範囲を超える数値に対するエラーを返す。
    pub(crate) fn number_out_of_range(sen: i64) -> Self {
        Self::NumberOutOfRange {
            message: format!("金額 {sen} 銭はJavaScriptの安全な整数範囲 (±2^53-1) を超えています"),
        }
    }

    /// 構文エラーを構築する。
    pub(crate) fn syntax(error: SyntaxError) -> Self {
        Self::Syntax {
            line: error.line(),
            column: error.column(),
            violation: ViolationType::from(error.violation()),
        }
    }
}

impl From<AmountError> for PeriodlessError {
    fn from(error: AmountError) -> Self {
        match error {
            AmountError::Negative { sen } => match safe_sen(sen) {
                Ok(safe) => Self::Amount {
                    reason: AmountErrorReason::Negative,
                    sen: Some(safe),
                },
                Err(out_of_range) => out_of_range,
            },
            AmountError::Overflow => Self::Amount {
                reason: AmountErrorReason::Overflow,
                sen: None,
            },
        }
    }
}

impl From<AccountIdError> for PeriodlessError {
    fn from(error: AccountIdError) -> Self {
        match error {
            AccountIdError::UndefinedCategory { category } => Self::AccountId {
                reason: AccountIdErrorReason::UndefinedCategory,
                category: Some(category),
            },
            AccountIdError::ReservedBitsSet => Self::AccountId {
                reason: AccountIdErrorReason::ReservedBitsSet,
                category: None,
            },
        }
    }
}

impl From<NormalizationError> for PeriodlessError {
    fn from(error: NormalizationError) -> Self {
        match error {
            NormalizationError::Unparsable => Self::Datetime {
                reason: DatetimeErrorReason::Unparsable,
                year: None,
            },
            NormalizationError::InvalidCalendar => Self::Datetime {
                reason: DatetimeErrorReason::InvalidCalendar,
                year: None,
            },
            NormalizationError::LeapSecondUnsupported => Self::Datetime {
                reason: DatetimeErrorReason::LeapSecondUnsupported,
                year: None,
            },
            NormalizationError::YearOutOfRange { year } => Self::Datetime {
                reason: DatetimeErrorReason::YearOutOfRange,
                year: Some(year),
            },
        }
    }
}

impl From<MemoError> for PeriodlessError {
    fn from(error: MemoError) -> Self {
        match error {
            MemoError::Empty => Self::Memo {
                reason: MemoErrorReason::Empty,
            },
        }
    }
}

impl From<LedgerError> for PeriodlessError {
    fn from(error: LedgerError) -> Self {
        match error {
            LedgerError::CommitTimeRegression => Self::Ledger {
                reason: LedgerErrorReason::CommitTimeRegression,
                index: None,
            },
            LedgerError::BrokenChain { index } => Self::Ledger {
                reason: LedgerErrorReason::BrokenChain,
                index: Some(index),
            },
            LedgerError::LinesNotNormalized { index } => Self::Ledger {
                reason: LedgerErrorReason::LinesNotNormalized,
                index: Some(index),
            },
        }
    }
}

impl From<GeneralLedgerError> for PeriodlessError {
    fn from(error: GeneralLedgerError) -> Self {
        match error {
            GeneralLedgerError::BalanceOverflow => Self::GeneralLedger {
                reason: GeneralLedgerErrorReason::BalanceOverflow,
            },
        }
    }
}

impl From<AmountOverflow> for PeriodlessError {
    fn from(error: AmountOverflow) -> Self {
        Self::AmountOverflow {
            amount_expression: error.amount_expression().to_owned(),
        }
    }
}

impl From<tsify::Error> for PeriodlessError {
    fn from(error: tsify::Error) -> Self {
        Self::NumberOutOfRange {
            message: error.to_string(),
        }
    }
}

/// 検出されたすべての違反を判別可能なユニオンの列へ詰め替える。
///
/// 一件でも表現できない違反（安全な整数範囲を超える合計など）があれば、
/// 全体を失敗させる。
pub(crate) fn validation_violations_from(
    errors: &periodless_core::ValidationErrors,
) -> Result<Vec<ValidationViolation>, PeriodlessError> {
    errors
        .errors()
        .iter()
        .map(ValidationViolation::try_from)
        .collect()
}

/// 検出されたすべての警告を判別可能なユニオンの列へ詰め替える。
///
/// 一件でも表現できない警告（安全な整数範囲を超える合計など）があれば、
/// 全体を失敗させる。
pub(crate) fn validation_warnings_from(
    warnings: &[ValidationWarning],
) -> Result<Vec<ValidationWarningDto>, PeriodlessError> {
    warnings
        .iter()
        .map(ValidationWarningDto::try_from)
        .collect()
}

/// JavaScriptの安全な整数範囲に収まる1銭単位の金額を検証する。
pub(crate) fn safe_sen(sen: i64) -> Result<i64, PeriodlessError> {
    const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

    if sen.abs() <= MAX_SAFE_INTEGER {
        Ok(sen)
    } else {
        Err(PeriodlessError::number_out_of_range(sen))
    }
}

/// 勘定科目IDを正準な十六進表記へ詰め替える。
///
/// 勘定科目IDは64bit整数であり、定義済みのIDはJavaScriptの安全な整数範囲を
/// 超えるため、文字列として報告する。
pub(crate) fn account_id_display(account_id: &periodless_core::AccountId) -> String {
    format!("{:#018x}", account_id.as_u64())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 負の金額はnegative理由として報告される() {
        let error = PeriodlessError::from(AmountError::Negative { sen: -100 });

        assert_eq!(
            error,
            PeriodlessError::Amount {
                reason: AmountErrorReason::Negative,
                sen: Some(-100),
            }
        );
    }

    #[test]
    fn 安全な整数範囲を超える銭はnumber_out_of_rangeとして報告される() {
        let error = safe_sen(9_007_199_254_740_992).expect_err("範囲を超える銭は拒否される");

        assert!(matches!(error, PeriodlessError::NumberOutOfRange { .. }));
    }

    #[test]
    fn 安全な整数範囲の銭は受理される() {
        assert_eq!(safe_sen(350_000), Ok(350_000));
        assert_eq!(safe_sen(-350_000), Ok(-350_000));
    }

    #[test]
    fn うるう秒の入力はleap_second_unsupported理由として報告される() {
        let error = PeriodlessError::from(NormalizationError::LeapSecondUnsupported);

        assert_eq!(
            error,
            PeriodlessError::Datetime {
                reason: DatetimeErrorReason::LeapSecondUnsupported,
                year: None,
            }
        );
    }
}
