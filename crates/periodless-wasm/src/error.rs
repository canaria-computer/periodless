//! WebAssemblyバインディングからTypeScriptへ報告するエラーの表現。
//!
//! ドメインのエラー型を、TypeScriptの判別可能なユニオンとして表現できる
//! 構造へ詰め替える。すべてのバリアントは構造体バリアントであり、`kind`タグ
//! による判別を可能にする。

use serde::Serialize;
use tsify::Tsify;

use periodless_core::{
    AccountIdError, AmountError, GeneralLedgerError, LedgerError, MemoError, NormalizationError,
    SupplementViolation, ValidationError, ValidationWarning,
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
    /// 基準への記帳の参照の参照先が、台帳のどの仕訳レコードにも一致しない。
    UnresolvedBasis,
    /// 基準への記帳の参照の参照先の位置に、償却の基準も認識の基準もない。
    BasisNotFound,
    /// 基準への記帳の参照を持つ仕訳が、基準に対応する損益勘定の明細をちょうど1行持たない。
    ProfitAndLossLineMismatch,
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
    /// 附随情報の内容が基準として妥当でないか、仕訳の明細と整合しない。
    Supplement {
        /// 附随情報の列内の位置（付与順、先頭を0とする）。
        position: usize,
        /// 違反の種類。
        violation: SupplementViolationDto,
    },
}

/// 附随情報の検証で検出された違反の種類。
///
/// ドメインの [`periodless_core::SupplementViolation`]
/// の一対一の表現である。勘定科目IDは十六進表記の文字列、金額は1銭単位の数値で報告する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SupplementViolationDto {
    /// 資産の勘定科目が償却対象（建物・備品・車両運搬具）でない。
    NonDepreciableAsset { account_id: String },
    /// 耐用月数が1未満である。
    InvalidUsefulLifeMonths { useful_life_months: u32 },
    /// 基準を付与した仕訳に、資産の勘定科目の借方明細がない。
    AssetDebitLineMissing { account_id: String },
    /// 残存価額と償却済みの額の合計が取得原価を超える。
    ResidualAndDepreciatedExceedCost { account_id: String },
    /// 償却済みの額の合計が、減価償却累計額の貸方明細と一致しない。
    AccumulatedDepreciationMismatch {
        total_already_depreciated_sen: i64,
        accumulated_depreciation_credit_sen: Option<i64>,
    },
    /// 経過勘定科目が前払費用・前受収益・未払費用・未収収益のいずれでもない。
    NonAccrualAccount { account_id: String },
    /// 対応する勘定科目が経過勘定になりうる費用・収益の標準科目でない。
    NonAccrualCounterpart { account_id: String },
    /// 経過勘定科目と対応する勘定科目の勘定区分が対応しない。
    CounterpartCategoryMismatch {
        accrual_account_id: String,
        counterpart_account_id: String,
    },
    /// 認識の算定方法の金額または元本が0である。
    ZeroAmount { amount_sen: i64 },
    /// 期間均等の月数または日数が1未満である。
    InvalidPeriodLength { length: u32 },
    /// 利息の年利率が0である。
    ZeroRate { numerator: i64, denominator: i64 },
}

impl TryFrom<&SupplementViolation> for SupplementViolationDto {
    type Error = PeriodlessError;

    fn try_from(violation: &SupplementViolation) -> Result<Self, PeriodlessError> {
        let violation = match violation {
            SupplementViolation::NonDepreciableAsset { account_id } => Self::NonDepreciableAsset {
                account_id: account_id_display(account_id),
            },
            SupplementViolation::InvalidUsefulLifeMonths { useful_life_months } => {
                Self::InvalidUsefulLifeMonths {
                    useful_life_months: *useful_life_months,
                }
            }
            SupplementViolation::AssetDebitLineMissing { account_id } => {
                Self::AssetDebitLineMissing {
                    account_id: account_id_display(account_id),
                }
            }
            SupplementViolation::ResidualAndDepreciatedExceedCost { account_id } => {
                Self::ResidualAndDepreciatedExceedCost {
                    account_id: account_id_display(account_id),
                }
            }
            SupplementViolation::AccumulatedDepreciationMismatch {
                total_already_depreciated,
                accumulated_depreciation_credit,
            } => Self::AccumulatedDepreciationMismatch {
                total_already_depreciated_sen: safe_sen(total_already_depreciated.as_sen())?,
                accumulated_depreciation_credit_sen: match accumulated_depreciation_credit {
                    Some(credit) => Some(safe_sen(credit.as_sen())?),
                    None => None,
                },
            },
            SupplementViolation::NonAccrualAccount { account_id } => Self::NonAccrualAccount {
                account_id: account_id_display(account_id),
            },
            SupplementViolation::NonAccrualCounterpart { account_id } => {
                Self::NonAccrualCounterpart {
                    account_id: account_id_display(account_id),
                }
            }
            SupplementViolation::CounterpartCategoryMismatch {
                accrual_account_id,
                counterpart_account_id,
            } => Self::CounterpartCategoryMismatch {
                accrual_account_id: account_id_display(accrual_account_id),
                counterpart_account_id: account_id_display(counterpart_account_id),
            },
            SupplementViolation::ZeroAmount { amount } => Self::ZeroAmount {
                amount_sen: safe_sen(amount.as_sen())?,
            },
            SupplementViolation::InvalidPeriodLength { length } => {
                Self::InvalidPeriodLength { length: *length }
            }
            SupplementViolation::ZeroRate { rate } => Self::ZeroRate {
                numerator: rate.numerator(),
                denominator: rate.denominator(),
            },
        };

        Ok(violation)
    }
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
            ValidationError::Supplement {
                position,
                violation,
            } => Self::Supplement {
                position: *position,
                violation: SupplementViolationDto::try_from(violation)?,
            },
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
        /// 基準への記帳の参照が指す仕訳レコードのハッシュ値（64桁の小文字十六進）。
        /// 基準への記帳の参照に関する違反以外では未設定。
        record_hash: Option<String>,
        /// 基準への記帳の参照が指す附随情報の列内の位置。基準への記帳の参照に関する違反以外では未設定。
        position: Option<u32>,
        /// 基準に対応する損益勘定の正準な十六進表記。損益勘定の明細に関する違反以外では未設定。
        account_id: Option<String>,
        /// 追記する仕訳にあった損益勘定の明細の行数。損益勘定の明細に関する違反以外では未設定。
        line_count: Option<usize>,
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
                record_hash: None,
                position: None,
                account_id: None,
                line_count: None,
            },
            LedgerError::BrokenChain { index } => Self::Ledger {
                reason: LedgerErrorReason::BrokenChain,
                index: Some(index),
                record_hash: None,
                position: None,
                account_id: None,
                line_count: None,
            },
            LedgerError::LinesNotNormalized { index } => Self::Ledger {
                reason: LedgerErrorReason::LinesNotNormalized,
                index: Some(index),
                record_hash: None,
                position: None,
                account_id: None,
                line_count: None,
            },
            LedgerError::UnresolvedBasis {
                record_hash,
                position,
            } => Self::Ledger {
                reason: LedgerErrorReason::UnresolvedBasis,
                index: None,
                record_hash: Some(record_hash.to_string()),
                position: Some(position),
                account_id: None,
                line_count: None,
            },
            LedgerError::BasisNotFound {
                record_hash,
                position,
            } => Self::Ledger {
                reason: LedgerErrorReason::BasisNotFound,
                index: None,
                record_hash: Some(record_hash.to_string()),
                position: Some(position),
                account_id: None,
                line_count: None,
            },
            LedgerError::ProfitAndLossLineMismatch {
                record_hash,
                position,
                account_id,
                line_count,
            } => Self::Ledger {
                reason: LedgerErrorReason::ProfitAndLossLineMismatch,
                index: None,
                record_hash: Some(record_hash.to_string()),
                position: Some(position),
                account_id: Some(account_id_display(&account_id)),
                line_count: Some(line_count),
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
    use periodless_core::{AccountId, Amount, Rate, RecordHash};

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

    #[test]
    fn 附随情報の違反は位置と種類を持つ違反に詰め替えられる() -> Result<(), PeriodlessError> {
        let 備品 = "0x10003f0000180000";

        let violation = ValidationViolation::try_from(&ValidationError::Supplement {
            position: 2,
            violation: SupplementViolation::NonDepreciableAsset {
                account_id: AccountId::new(0x1000_3F00_0018_0000)?,
            },
        })?;

        assert_eq!(
            violation,
            ValidationViolation::Supplement {
                position: 2,
                violation: SupplementViolationDto::NonDepreciableAsset {
                    account_id: 備品.to_owned(),
                },
            }
        );

        Ok(())
    }

    #[test]
    fn 附随情報の違反の種類はドメインの違反と一対一に詰め替えられる() -> Result<(), PeriodlessError>
    {
        let 現金 = "0x1000ffff00010000";
        let 売上 = "0x5000000000010000";
        let 現金の科目 = AccountId::new(0x1000_FFFF_0001_0000)?;
        let 売上の科目 = AccountId::new(0x5000_0000_0001_0000)?;
        let 千円 = Amount::from_yen(1_000)?;

        let violations = [
            SupplementViolation::InvalidUsefulLifeMonths {
                useful_life_months: 0,
            },
            SupplementViolation::AssetDebitLineMissing {
                account_id: 現金の科目,
            },
            SupplementViolation::ResidualAndDepreciatedExceedCost {
                account_id: 現金の科目,
            },
            SupplementViolation::AccumulatedDepreciationMismatch {
                total_already_depreciated: 千円,
                accumulated_depreciation_credit: Some(千円),
            },
            SupplementViolation::AccumulatedDepreciationMismatch {
                total_already_depreciated: 千円,
                accumulated_depreciation_credit: None,
            },
            SupplementViolation::NonAccrualAccount {
                account_id: 現金の科目,
            },
            SupplementViolation::NonAccrualCounterpart {
                account_id: 現金の科目,
            },
            SupplementViolation::CounterpartCategoryMismatch {
                accrual_account_id: 現金の科目,
                counterpart_account_id: 売上の科目,
            },
            SupplementViolation::ZeroAmount { amount: 千円 },
            SupplementViolation::InvalidPeriodLength { length: 0 },
            SupplementViolation::ZeroRate { rate: Rate::ZERO },
        ];

        let expected = [
            SupplementViolationDto::InvalidUsefulLifeMonths {
                useful_life_months: 0,
            },
            SupplementViolationDto::AssetDebitLineMissing {
                account_id: 現金.to_owned(),
            },
            SupplementViolationDto::ResidualAndDepreciatedExceedCost {
                account_id: 現金.to_owned(),
            },
            SupplementViolationDto::AccumulatedDepreciationMismatch {
                total_already_depreciated_sen: 100_000,
                accumulated_depreciation_credit_sen: Some(100_000),
            },
            SupplementViolationDto::AccumulatedDepreciationMismatch {
                total_already_depreciated_sen: 100_000,
                accumulated_depreciation_credit_sen: None,
            },
            SupplementViolationDto::NonAccrualAccount {
                account_id: 現金.to_owned(),
            },
            SupplementViolationDto::NonAccrualCounterpart {
                account_id: 現金.to_owned(),
            },
            SupplementViolationDto::CounterpartCategoryMismatch {
                accrual_account_id: 現金.to_owned(),
                counterpart_account_id: 売上.to_owned(),
            },
            SupplementViolationDto::ZeroAmount {
                amount_sen: 100_000,
            },
            SupplementViolationDto::InvalidPeriodLength { length: 0 },
            SupplementViolationDto::ZeroRate {
                numerator: 0,
                denominator: 1,
            },
        ];

        let converted = violations
            .iter()
            .map(SupplementViolationDto::try_from)
            .collect::<Result<Vec<_>, _>>()?;

        assert_eq!(converted, expected);

        Ok(())
    }

    #[test]
    fn 基準への記帳の参照の違反は参照先と位置を持つ台帳エラーに詰め替えられる()
    -> Result<(), PeriodlessError> {
        let 参照先 = RecordHash::GENESIS;
        let 損益勘定 = "0x40000000000b0000";

        let unresolved = PeriodlessError::from(LedgerError::UnresolvedBasis {
            record_hash: 参照先,
            position: 3,
        });

        assert_eq!(
            unresolved,
            PeriodlessError::Ledger {
                reason: LedgerErrorReason::UnresolvedBasis,
                index: None,
                record_hash: Some(参照先.to_string()),
                position: Some(3),
                account_id: None,
                line_count: None,
            }
        );

        let not_found = PeriodlessError::from(LedgerError::BasisNotFound {
            record_hash: 参照先,
            position: 3,
        });

        assert_eq!(
            not_found,
            PeriodlessError::Ledger {
                reason: LedgerErrorReason::BasisNotFound,
                index: None,
                record_hash: Some(参照先.to_string()),
                position: Some(3),
                account_id: None,
                line_count: None,
            }
        );

        let line_mismatch = PeriodlessError::from(LedgerError::ProfitAndLossLineMismatch {
            record_hash: 参照先,
            position: 3,
            account_id: AccountId::new(0x4000_0000_000B_0000)?,
            line_count: 0,
        });

        assert_eq!(
            line_mismatch,
            PeriodlessError::Ledger {
                reason: LedgerErrorReason::ProfitAndLossLineMismatch,
                index: None,
                record_hash: Some(参照先.to_string()),
                position: Some(3),
                account_id: Some(損益勘定.to_owned()),
                line_count: Some(0),
            }
        );

        Ok(())
    }
}
