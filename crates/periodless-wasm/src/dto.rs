//! TypeScriptへ露出するデータ転送オブジェクトと、ドメイン型との詰め替え。
//!
//! 勘定科目IDは64bit整数であり、定義済みのIDはJavaScriptの安全な整数範囲を
//! 超えるため、正準な十六進表記の文字列で表現する。金額は1銭単位の数値で
//! 表現し、安全な整数範囲を超える値は [`crate::error::PeriodlessError`]
//! の `number_out_of_range` として報告する。

use serde::{Deserialize, Serialize};
use tsify::Tsify;

use periodless_core::{AccountId, JournalLine as CoreJournalLine};
use periodless_journal_dsl::DescribedDetail as DslDescribedDetail;
use periodless_journal_dsl::DescribedLine as DslDescribedLine;
use periodless_journal_dsl::JournalEntryDescription as DslJournalEntryDescription;

use crate::error::{PeriodlessError, ValidationWarningDto, account_id_display, safe_sen};

/// 十六進表記の文字列から勘定科目IDを構築する。
///
/// 任意の `0x` / `0X` 接頭辞と桁区切りの `_` を許容し、大文字小文字を
/// 区別しない。勘定区分と予約ビットの検証は
/// [`periodless_core::AccountId::new`] に従う。
pub(crate) fn account_id_from_hex(hex: &str) -> Result<AccountId, PeriodlessError> {
    let trimmed = hex.trim();
    let digits = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed)
        .replace('_', "");

    let value = u64::from_str_radix(&digits, 16).map_err(|_| invalid_hex_format())?;

    AccountId::new(value).map_err(PeriodlessError::from)
}

fn invalid_hex_format() -> PeriodlessError {
    PeriodlessError::AccountId {
        reason: crate::error::AccountIdErrorReason::InvalidHexFormat,
        category: None,
    }
}

/// 勘定区分。勘定科目IDの上位4ビットが表す区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum AccountCategory {
    /// 資産。
    Asset,
    /// 負債。
    Liability,
    /// 純資産。
    Equity,
    /// 費用。
    Expense,
    /// 収益。
    Revenue,
    /// 評価勘定科目。
    Valuation,
}

/// 勘定科目IDの情報。正準な十六進表記と勘定区分、借方性質を保持する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct AccountIdInfo {
    /// 正準な十六進表記（`0x` + 16桁の小文字十六進）。
    pub account_id: String,
    /// 勘定区分。
    pub category: AccountCategory,
    /// 勘定区分の性質が借方である（資産・費用である）。
    pub debit_nature: bool,
}

impl From<AccountId> for AccountIdInfo {
    fn from(account_id: AccountId) -> Self {
        Self {
            account_id: account_id_display(&account_id),
            category: account_category(account_id),
            debit_nature: account_debit_nature(account_id),
        }
    }
}

/// 勘定区分を勘定科目IDの上位4ビットから分類する。
fn account_category(account_id: AccountId) -> AccountCategory {
    match account_id.as_u64() >> 60 {
        0b0001 => AccountCategory::Asset,
        0b0010 => AccountCategory::Liability,
        0b0011 => AccountCategory::Equity,
        0b0100 => AccountCategory::Expense,
        0b0101 => AccountCategory::Revenue,
        _ => AccountCategory::Valuation,
    }
}

/// 勘定区分の性質が借方であるかどうか。
///
/// `periodless-core` の総勘定元帳における走査残高の符号の向き
/// （資産・費用を借方性質とする）に一致させる。
fn account_debit_nature(account_id: AccountId) -> bool {
    matches!(account_id.as_u64() >> 60, 0b0001 | 0b0100)
}

/// 一件の明細。科目名と、入力に現れたままの金額表現を保持する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct DescribedDetail {
    /// 入力に現れたままの科目名。
    pub account_name: String,
    /// 入力に現れたままの金額表現。
    pub amount_expression: String,
}

impl From<&DslDescribedDetail> for DescribedDetail {
    fn from(detail: &DslDescribedDetail) -> Self {
        Self {
            account_name: detail.account_name().to_owned(),
            amount_expression: detail.amount_expression().to_owned(),
        }
    }
}

/// 一件の明細行。借方と貸方の明細の有無を行の並び順で保持する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct DescribedLine {
    /// 借方の明細。省略されている場合は存在しない。
    #[tsify(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debit: Option<DescribedDetail>,
    /// 貸方の明細。省略されている場合は存在しない。
    #[tsify(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credit: Option<DescribedDetail>,
}

impl From<&DslDescribedLine> for DescribedLine {
    fn from(line: &DslDescribedLine) -> Self {
        Self {
            debit: line.debit().map(DescribedDetail::from),
            credit: line.credit().map(DescribedDetail::from),
        }
    }
}

/// 仕訳DSLの構文解析結果。明細行の並びと、両側の明細列を保持する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct ParsedDescription {
    /// 明細行の列（入力での行の並び順）。
    pub lines: Vec<DescribedLine>,
    /// 借方明細の列（入力での出現順）。
    pub debits: Vec<DescribedDetail>,
    /// 貸方明細の列（入力での出現順）。
    pub credits: Vec<DescribedDetail>,
}

impl From<&DslJournalEntryDescription> for ParsedDescription {
    fn from(description: &DslJournalEntryDescription) -> Self {
        Self {
            lines: description.lines().map(DescribedLine::from).collect(),
            debits: description.debits().map(DescribedDetail::from).collect(),
            credits: description.credits().map(DescribedDetail::from).collect(),
        }
    }
}

/// 一件の仕訳明細。正準な十六進表記の勘定科目IDと1銭単位の金額。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Tsify)]
pub struct JournalLine {
    /// 正準な十六進表記の勘定科目ID。
    pub account_id: String,
    /// 1銭単位の金額。
    pub amount_sen: i64,
}

impl TryFrom<&CoreJournalLine> for JournalLine {
    type Error = PeriodlessError;

    fn try_from(line: &CoreJournalLine) -> Result<Self, Self::Error> {
        Ok(Self {
            account_id: account_id_display(&line.account_id()),
            amount_sen: safe_sen(line.amount().as_sen())?,
        })
    }
}

/// TypeScriptから渡す仕訳の入力。日時はRFC3339形式の文字列で与える。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Tsify)]
pub struct JournalEntryInput {
    /// 取引日時（RFC3339）。
    pub transaction_at: String,
    /// コミット日時（RFC3339）。
    pub committed_at: String,
    /// 借方明細の列。正規化順でなくても受理され、記録時に正規化される。
    pub debits: Vec<JournalLine>,
    /// 貸方明細の列。正規化順でなくても受理され、記録時に正規化される。
    pub credits: Vec<JournalLine>,
    /// 適用通信欄。省略または空文字列の扱いはドメインに従う。
    #[tsify(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memo: Option<String>,
}

/// 台帳へ追記済みの仕訳レコード。正準文字列の日時とレコードハッシュを保持する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct JournalEntryRecord {
    /// 取引日時の正準文字列 `YYYYMMDDTHHMMSS.sssZ`。
    pub transaction_at: String,
    /// コミット日時の正準文字列 `YYYYMMDDTHHMMSS.sssZ`。
    pub committed_at: String,
    /// 借方明細の列（正規化順）。
    pub debits: Vec<JournalLine>,
    /// 貸方明細の列（正規化順）。
    pub credits: Vec<JournalLine>,
    /// 適用通信欄。未設定の場合は存在しない。
    #[tsify(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memo: Option<String>,
    /// このレコードのハッシュ値（64桁の小文字十六進）。
    pub record_hash: String,
    /// 前レコードのハッシュ値。最初のレコードでは32桁のゼロ。
    pub previous_record_hash: String,
}

impl TryFrom<&periodless_core::JournalEntryRecord> for JournalEntryRecord {
    type Error = PeriodlessError;

    fn try_from(record: &periodless_core::JournalEntryRecord) -> Result<Self, Self::Error> {
        let journal_entry = record.journal_entry();

        Ok(Self {
            transaction_at: journal_entry.transaction_at().canonical_string(),
            committed_at: journal_entry.committed_at().canonical_string(),
            debits: try_collect(journal_entry.debits().iter())?,
            credits: try_collect(journal_entry.credits().iter())?,
            memo: journal_entry.memo().map(|memo| memo.as_str().to_owned()),
            record_hash: record.record_hash().to_string(),
            previous_record_hash: record.previous_record_hash().to_string(),
        })
    }
}

/// 台帳への追記結果。追記済みレコードと、検証で検出された警告を保持する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct RecordedEntry {
    /// 取引日時の正準文字列 `YYYYMMDDTHHMMSS.sssZ`。
    pub transaction_at: String,
    /// コミット日時の正準文字列 `YYYYMMDDTHHMMSS.sssZ`。
    pub committed_at: String,
    /// 借方明細の列（正規化順）。
    pub debits: Vec<JournalLine>,
    /// 貸方明細の列（正規化順）。
    pub credits: Vec<JournalLine>,
    /// 適用通信欄。未設定の場合は存在しない。
    #[tsify(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memo: Option<String>,
    /// このレコードのハッシュ値（64桁の小文字十六進）。
    pub record_hash: String,
    /// 前レコードのハッシュ値。最初のレコードでは32桁のゼロ。
    pub previous_record_hash: String,
    /// 検証で検出された警告（空の場合もある）。
    pub warnings: Vec<ValidationWarningDto>,
}

impl RecordedEntry {
    /// 追記済みレコードと警告から構築する。
    pub(crate) fn from_record(
        record: &periodless_core::JournalEntryRecord,
        warnings: Vec<ValidationWarningDto>,
    ) -> Result<Self, PeriodlessError> {
        let entry = JournalEntryRecord::try_from(record)?;

        Ok(Self {
            transaction_at: entry.transaction_at,
            committed_at: entry.committed_at,
            debits: entry.debits,
            credits: entry.credits,
            memo: entry.memo,
            record_hash: entry.record_hash,
            previous_record_hash: entry.previous_record_hash,
            warnings,
        })
    }
}

/// 転記行の借方・貸方の区別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Tsify)]
#[serde(rename_all = "snake_case")]
pub enum PostingSide {
    /// 借方への転記。
    Debit,
    /// 貸方への転記。
    Credit,
}

impl From<periodless_core::LedgerPostingSide> for PostingSide {
    fn from(side: periodless_core::LedgerPostingSide) -> Self {
        match side {
            periodless_core::LedgerPostingSide::Debit => Self::Debit,
            periodless_core::LedgerPostingSide::Credit => Self::Credit,
        }
    }
}

/// 総勘定元帳の転記行。元の仕訳レコードの明細一件に対応する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct LedgerPosting {
    /// 取引日時の正準文字列 `YYYYMMDDTHHMMSS.sssZ`。
    pub transaction_at: String,
    /// 取引ID（仕丁）。転記元の仕訳レコードのレコードハッシュ。
    pub transaction_id: String,
    /// 借方・貸方の区別。
    pub side: PostingSide,
    /// 1銭単位の金額。
    pub amount_sen: i64,
    /// 走査残高（1銭単位の符号付き）。
    pub running_balance_sen: i64,
}

impl TryFrom<&periodless_core::LedgerPosting> for LedgerPosting {
    type Error = PeriodlessError;

    fn try_from(posting: &periodless_core::LedgerPosting) -> Result<Self, Self::Error> {
        Ok(Self {
            transaction_at: posting.transaction_at().canonical_string(),
            transaction_id: posting.transaction_id().to_string(),
            side: PostingSide::from(posting.side()),
            amount_sen: safe_sen(posting.amount().as_sen())?,
            running_balance_sen: safe_sen(posting.running_balance())?,
        })
    }
}

/// 総勘定元帳の勘定ページ。一つの勘定科目への転記の記帳順な列。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct AccountLedgerPage {
    /// 正準な十六進表記の勘定科目ID。
    pub account_id: String,
    /// 転記行の列（記帳順）。
    pub postings: Vec<LedgerPosting>,
    /// 借方転記の合計（1銭単位）。
    pub total_debit_sen: i64,
    /// 貸方転記の合計（1銭単位）。
    pub total_credit_sen: i64,
    /// 最終走査残高（1銭単位の符号付き）。転記が一件もない場合は0。
    pub closing_balance_sen: i64,
}

impl TryFrom<&periodless_core::AccountLedgerPage> for AccountLedgerPage {
    type Error = PeriodlessError;

    fn try_from(page: &periodless_core::AccountLedgerPage) -> Result<Self, Self::Error> {
        Ok(Self {
            account_id: account_id_display(&page.account_id()),
            postings: try_collect(page.postings().iter())?,
            total_debit_sen: safe_sen(page.total_debit().as_sen())?,
            total_credit_sen: safe_sen(page.total_credit().as_sen())?,
            closing_balance_sen: safe_sen(page.closing_balance())?,
        })
    }
}

/// 総勘定元帳。台帳の全レコードから計算される導出ビュー。
///
/// ページは勘定科目IDの昇順に並ぶ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Tsify)]
pub struct GeneralLedgerView {
    /// 勘定ページの列（勘定科目ID昇順）。
    pub pages: Vec<AccountLedgerPage>,
}

impl TryFrom<&periodless_core::GeneralLedger> for GeneralLedgerView {
    type Error = PeriodlessError;

    fn try_from(view: &periodless_core::GeneralLedger) -> Result<Self, Self::Error> {
        Ok(Self {
            pages: try_collect(view.accounts().map(|(_, page)| page))?,
        })
    }
}

/// 変換が失敗しうる要素の列を一括で変換する。
///
/// 一件でも失敗すれば全体を失敗させる。
pub(crate) fn try_collect<T, U>(items: impl IntoIterator<Item = T>) -> Result<Vec<U>, U::Error>
where
    U: TryFrom<T>,
{
    items.into_iter().map(U::try_from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use periodless_core::Amount;

    const 現金: u64 = 0x1000_FFFF_0001_0000;
    const 売上: u64 = 0x5000_0000_0001_0000;

    #[test]
    fn 十六進表記から正準な勘定科目IDを構築する() {
        let 構築 =
            account_id_from_hex("0x1000_FFFF_0001_0000").expect("定義済みの勘定科目IDである");
        let 情報 = AccountIdInfo::from(構築);

        assert_eq!(情報.account_id, "0x1000ffff00010000");
        assert_eq!(情報.category, AccountCategory::Asset);
        assert!(情報.debit_nature);
    }

    #[test]
    fn 接頭辞と桁区切りを省いた十六進表記も受理される() {
        let 一つ目 = account_id_from_hex("1000ffff00010000").expect("十六進表記である");
        let 二つ目 = account_id_from_hex("0X1000_FFFF_0001_0000").expect("十六進表記である");

        assert_eq!(一つ目.as_u64(), 現金);
        assert_eq!(二つ目.as_u64(), 現金);
    }

    #[test]
    fn 解析できない十六進表記はinvalid_hex_formatで拒否される() {
        let error = account_id_from_hex("16桁ではない").expect_err("十六進表記ではない");

        assert_eq!(
            error,
            PeriodlessError::AccountId {
                reason: crate::error::AccountIdErrorReason::InvalidHexFormat,
                category: None,
            }
        );
    }

    #[test]
    fn 未定義の勘定区分はundefined_categoryで拒否される() {
        let error = account_id_from_hex("0x7000_0000_0001_0000").expect_err("未定義の区分である");

        assert!(matches!(
            error,
            PeriodlessError::AccountId {
                reason: crate::error::AccountIdErrorReason::UndefinedCategory,
                category: Some(0b0111),
            }
        ));
    }

    #[test]
    fn 勘定区分は上位4ビットから分類される() {
        let categories = [
            (0x1000_0000_0001_0000, AccountCategory::Asset),
            (0x2000_0000_0001_0000, AccountCategory::Liability),
            (0x3000_0000_0001_0000, AccountCategory::Equity),
            (0x4000_0000_0001_0000, AccountCategory::Expense),
            (0x5000_0000_0001_0000, AccountCategory::Revenue),
            (0x6000_0000_0001_0000, AccountCategory::Valuation),
        ];

        for (id, category) in categories {
            let 情報 = AccountIdInfo::from(AccountId::new(id).expect("定義済みの勘定区分である"));

            assert_eq!(情報.category, category);
        }
    }

    #[test]
    fn 貸方性質の勘定区分はdebit_natureが偽である() {
        let 売上の科目 = AccountId::new(売上).expect("定義済みの勘定科目IDである");

        assert!(!AccountIdInfo::from(売上の科目).debit_nature);

        let 現金の科目 = AccountId::new(現金).expect("定義済みの勘定科目IDである");

        assert!(AccountIdInfo::from(現金の科目).debit_nature);
    }

    #[test]
    fn 仕訳行は正準な十六進表記と安全な範囲の銭で詰め替えられる() {
        let line = CoreJournalLine::new(
            AccountId::new(現金).expect("定義済みの勘定科目IDである"),
            Amount::from_yen(3_500).expect("非負の金額である"),
        );
        let dto = JournalLine::try_from(&line).expect("安全な範囲の金額である");

        assert_eq!(
            dto,
            JournalLine {
                account_id: "0x1000ffff00010000".to_owned(),
                amount_sen: 350_000,
            }
        );
    }

    #[test]
    fn 安全な範囲を超える金額の仕訳行は詰め替えに失敗する() {
        let line = CoreJournalLine::new(
            AccountId::new(現金).expect("定義済みの勘定科目IDである"),
            Amount::new(9_007_199_254_740_992).expect("i64の範囲内である"),
        );

        let error = JournalLine::try_from(&line).expect_err("安全な範囲を超えている");

        assert!(matches!(error, PeriodlessError::NumberOutOfRange { .. }));
    }

    #[test]
    fn try_collectは一件の失敗で全体を失敗させる() {
        let 成功: Result<Vec<i64>, std::convert::Infallible> =
            try_collect([1u8, 2u8].into_iter().map(i64::from));

        assert_eq!(成功, Ok(vec![1, 2]));
    }
}
