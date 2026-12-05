//! 成功値とエラーを一つの判別可能なユニオンで返すアウトカム型。
//!
//! バインディングの関数は例外を投げず、このユニオンを返す。TypeScript側は
//! `type`タグによる網羅チェックで成功と失敗を扱う。

use serde::Serialize;
use tsify::Tsify;

use crate::dto::{
    AccountIdInfo, AccountLedgerPage, GeneralLedgerView, JournalEntryRecord, ParsedDescription,
    RecordedEntry,
};
use crate::error::{PeriodlessError, ValidationWarningDto};

/// `parse_description` の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParseDescriptionOutcome {
    /// 構文解析に成功した。
    Success { value: ParsedDescription },
    /// 構文違反を検出した。
    Failure { error: PeriodlessError },
}

/// `validate_description` の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ValidateDescriptionOutcome {
    /// 検証に成功した。違反はなく、警告がある場合もある。
    Success { warnings: Vec<ValidationWarningDto> },
    /// 違反を検出した。
    Failure { error: PeriodlessError },
}

/// `print_description` の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PrintDescriptionOutcome {
    /// 整形に成功した。
    Success { text: String },
    /// 構文違反を検出した。
    Failure { error: PeriodlessError },
}

/// `amount_as_integer` の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AmountIntegerOutcome {
    /// 金額表現の整数値への変換に成功した。
    Success { value: i64 },
    /// 変換に失敗した。
    Failure { error: PeriodlessError },
}

/// `normalize_account_id` の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AccountIdOutcome {
    /// 勘定科目IDの構築に成功した。
    Success { value: AccountIdInfo },
    /// 構築に失敗した。
    Failure { error: PeriodlessError },
}

/// 台帳への追記の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LedgerAppendOutcome {
    /// 追記に成功した。
    Success { value: RecordedEntry },
    /// 追記を拒否した。
    Failure { error: PeriodlessError },
}

/// 台帳の検証の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LedgerVerifyOutcome {
    /// 全レコードのハッシュ連鎖と明細の正規化順を確認した。
    Success {},
    /// 検証に失敗した。
    Failure { error: PeriodlessError },
}

/// 台帳の全レコードの取得を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LedgerRecordsOutcome {
    /// 取得に成功した。
    Success { records: Vec<JournalEntryRecord> },
    /// 取得に失敗した。
    Failure { error: PeriodlessError },
}

/// 総勘定元帳の生成の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GeneralLedgerOutcome {
    /// 生成に成功した。
    Success { value: GeneralLedgerView },
    /// 生成に失敗した。
    Failure { error: PeriodlessError },
}

/// 勘定ページの抽出の成功と失敗を表す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AccountPageOutcome {
    /// 抽出に成功した。転記が一件もない勘定科目では空のページを返す。
    Success { page: AccountLedgerPage },
    /// 抽出に失敗した。
    Failure { error: PeriodlessError },
}
