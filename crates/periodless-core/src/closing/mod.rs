//! 決算。台帳のスナップショットから導出した決算の基準に、期末日とパラメータ
//! をかけて決算整理仕訳を算定し、台帳へ追記して決算リリースを作る。

mod proration;

use crate::account_id::AccountId;
use crate::amount::Amount;
use crate::calendar_date::CalendarDate;
use crate::rate::Rate;
use crate::record_hash::RecordHash;
use crate::supplement::{BasisReference, ClosingAdjustmentKind};
use crate::validation::ValidationErrors;
use crate::{CommittedAt, TransactionAt, ValidatedJournalEntry};
use core::fmt::{Display, Formatter, Result as FormatResult};

/// 決算の入力・算定・追記のどこかに違反があったことを表すエラー。
///
/// どの整理・どの勘定科目・どの仕訳に関する違反かを識別できる情報を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClosingError {
    /// 期末日が与えられていない。
    MissingClosingOn,
    /// 決算整理仕訳の取引日時が与えられていない。
    MissingTransactedAt,
    /// 決算整理仕訳のコミット日時が与えられていない。
    MissingCommittedAt,
    /// 貸倒見積率が売上債権以外の勘定科目に与えられた。
    DoubtfulAccountRateNotReceivable { account_id: AccountId },
    /// 同じ売上債権に貸倒見積率が2回与えられた。
    DuplicateDoubtfulAccountRate { account_id: AccountId },
    /// 繰越商品または仕入に残高があるのに、期末商品棚卸高が与えられていない。
    MissingMerchandiseInventory,
    /// 貯蔵品または消耗品費に残高があるのに、期末貯蔵品棚卸高が与えられていない。
    MissingSuppliesInventory,
    /// 借方残高のある売上債権に、貸倒見積率が与えられていない。
    MissingDoubtfulAccountRate { account_id: AccountId },
    /// 仮払法人税等に残高があるのに、確定した法人税等の額が与えられていない。
    MissingDeterminedIncomeTaxes,
    /// 確定した法人税等の額が仮払法人税等の借方残高より小さい。
    PrepaidIncomeTaxesRemain {
        determined_income_taxes: Amount,
        prepaid_income_taxes: Amount,
    },
    /// 算定の対象となる勘定科目への記帳が、附随情報で説明されていない。
    UnexplainedPosting {
        /// 説明されていない記帳を含む仕訳レコードのハッシュ。手動で加えた
        /// 決算整理仕訳については未設定。
        record_hash: Option<RecordHash>,
        account_id: AccountId,
    },
    /// 計上済みの償却額が、期末日における累計目標額を超えている。
    DepreciationExceedsTarget {
        reference: BasisReference,
        target: Amount,
        posted: Amount,
    },
    /// 決算整理後に残ってはならない勘定科目に残高が残っている。
    ResidualBalance { account_id: AccountId, balance: i64 },
    /// 決算整理仕訳のコミット日時が、直近のレコードのコミット日時より前である。
    CommitTimeRegression,
    /// 残高の集計が符号付き64bit整数の範囲を超えた。
    BalanceOverflow,
    /// 按分の算出結果が符号付き64bit整数の範囲を超えた。
    Overflow,
    /// 手動で加えた決算整理仕訳の基準への記帳の参照が、台帳の基準に解決できないか、
    /// 基準に対応する損益勘定の明細が2行以上ある。
    ManualBasisPostingRejected {
        entry_index: usize,
        reference: BasisReference,
    },
    /// 手動で加えた決算整理仕訳が、仕訳としての検証に違反した。
    ManualEntryRejected {
        entry_index: usize,
        errors: ValidationErrors,
    },
    /// 自動算定した決算整理仕訳が、仕訳としての検証に違反した。
    AdjustmentEntryRejected {
        kind: ClosingAdjustmentKind,
        errors: ValidationErrors,
    },
}

impl Display for ClosingError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        match self {
            ClosingError::MissingClosingOn => write!(formatter, "期末日が与えられていません"),
            ClosingError::MissingTransactedAt => {
                write!(formatter, "決算整理仕訳の取引日時が与えられていません")
            }
            ClosingError::MissingCommittedAt => {
                write!(formatter, "決算整理仕訳のコミット日時が与えられていません")
            }
            ClosingError::DoubtfulAccountRateNotReceivable { account_id } => write!(
                formatter,
                "勘定科目 {:#018x} は売上債権ではないため、貸倒見積率を与えられません",
                account_id.as_u64()
            ),
            ClosingError::DuplicateDoubtfulAccountRate { account_id } => write!(
                formatter,
                "勘定科目 {:#018x} に貸倒見積率が2回与えられています",
                account_id.as_u64()
            ),
            ClosingError::MissingMerchandiseInventory => write!(
                formatter,
                "繰越商品または仕入に残高がありますが、期末商品棚卸高が与えられていません"
            ),
            ClosingError::MissingSuppliesInventory => write!(
                formatter,
                "貯蔵品または消耗品費に残高がありますが、期末貯蔵品棚卸高が与えられていません"
            ),
            ClosingError::MissingDoubtfulAccountRate { account_id } => write!(
                formatter,
                "売上債権 {:#018x} に借方残高がありますが、貸倒見積率が与えられていません",
                account_id.as_u64()
            ),
            ClosingError::MissingDeterminedIncomeTaxes => write!(
                formatter,
                "仮払法人税等に残高がありますが、確定した法人税等の額が与えられていません"
            ),
            ClosingError::PrepaidIncomeTaxesRemain {
                determined_income_taxes,
                prepaid_income_taxes,
            } => write!(
                formatter,
                "確定した法人税等の額 {determined_income_taxes} 円が仮払法人税等の借方残高 {prepaid_income_taxes} 円より小さいため、仮払法人税等に残高が残ります"
            ),
            ClosingError::UnexplainedPosting {
                record_hash,
                account_id,
            } => match record_hash {
                Some(record_hash) => write!(
                    formatter,
                    "レコード {record_hash} の勘定科目 {:#018x} への記帳が、附随情報で説明されていません",
                    account_id.as_u64()
                ),
                None => write!(
                    formatter,
                    "手動で加えた決算整理仕訳の勘定科目 {:#018x} への記帳が、附随情報で説明されていません",
                    account_id.as_u64()
                ),
            },
            ClosingError::DepreciationExceedsTarget {
                reference,
                target,
                posted,
            } => write!(
                formatter,
                "レコード {} の附随情報の位置 {} の償却の基準について、計上済みの償却額 {posted} 円が期末日の累計目標額 {target} 円を超えています",
                reference.record_hash(),
                reference.position()
            ),
            ClosingError::ResidualBalance {
                account_id,
                balance,
            } => write!(
                formatter,
                "決算整理後に勘定科目 {:#018x} に残高 {balance} 銭が残っています",
                account_id.as_u64()
            ),
            ClosingError::CommitTimeRegression => write!(
                formatter,
                "決算整理仕訳のコミット日時が直近のレコードのコミット日時より前です"
            ),
            ClosingError::BalanceOverflow => write!(
                formatter,
                "残高の集計が符号付き64bit整数の範囲を超えています"
            ),
            ClosingError::Overflow => write!(
                formatter,
                "按分の算出結果が符号付き64bit整数の範囲を超えています"
            ),
            ClosingError::ManualBasisPostingRejected {
                entry_index,
                reference,
            } => write!(
                formatter,
                "{}番目に手動で加えた決算整理仕訳の基準への記帳の参照（レコード {} の位置 {}）が、台帳の基準に解決できないか、基準に対応する損益勘定の明細が2行以上あります",
                entry_index + 1,
                reference.record_hash(),
                reference.position()
            ),
            ClosingError::ManualEntryRejected {
                entry_index,
                errors,
            } => write!(
                formatter,
                "{}番目に手動で加えた決算整理仕訳が仕訳としての検証に違反しています: {errors}",
                entry_index + 1
            ),
            ClosingError::AdjustmentEntryRejected { kind, errors } => write!(
                formatter,
                "自動算定した決算整理仕訳（{kind}）が仕訳としての検証に違反しています: {errors}"
            ),
        }
    }
}

impl core::error::Error for ClosingError {}

/// 決算で検出したすべての違反。
///
/// 1件でも違反があれば決算リリースは確定せず、台帳へ仕訳を追記しないため、
/// 呼び出し元は検出した違反をすべて受け取る。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosingErrors(Vec<ClosingError>);

impl ClosingErrors {
    /// 違反の列から構築する。
    pub fn new(errors: Vec<ClosingError>) -> Self {
        Self(errors)
    }

    /// 違反が一件もない場合に `true`。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// 検出した違反。
    pub fn errors(&self) -> &[ClosingError] {
        &self.0
    }

    /// 検出した違反を消費して取り出す。
    pub fn into_errors(self) -> Vec<ClosingError> {
        self.0
    }
}

impl Display for ClosingErrors {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        for (index, error) in self.0.iter().enumerate() {
            if index > 0 {
                writeln!(formatter)?;
            }

            write!(formatter, "{error}")?;
        }

        Ok(())
    }
}

impl core::error::Error for ClosingErrors {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        self.0
            .first()
            .map(|error| error as &(dyn core::error::Error + 'static))
    }
}

impl From<Vec<ClosingError>> for ClosingErrors {
    fn from(errors: Vec<ClosingError>) -> Self {
        Self(errors)
    }
}

impl From<crate::trial_balance::TrialBalanceError> for ClosingError {
    fn from(error: crate::trial_balance::TrialBalanceError) -> Self {
        match error {
            crate::trial_balance::TrialBalanceError::Overflow => ClosingError::BalanceOverflow,
        }
    }
}

/// 決算。決算整理仕訳を算定するための入力。
///
/// 期末日・決算整理仕訳の取引日時・コミット日時は必須であり、任意の入力と
/// して、利用者が手動で加える決算整理仕訳、期末商品棚卸高、期末貯蔵品棚卸高、
/// 売上債権ごとの貸倒見積率、確定した法人税等の額を保持できる。必須の入力が
/// 欠けている場合や、貸倒見積率の対象が売上債権でない場合は、決算の算定時に
/// 違反として返される。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Closing {
    closing_on: Option<CalendarDate>,
    transacted_at: Option<TransactionAt>,
    committed_at: Option<CommittedAt>,
    manual_entries: Vec<ValidatedJournalEntry>,
    merchandise_inventory: Option<Amount>,
    supplies_inventory: Option<Amount>,
    doubtful_account_rates: Vec<(AccountId, Rate)>,
    determined_income_taxes: Option<Amount>,
}

impl Closing {
    /// 未設定の決算を返す。
    pub fn new() -> Self {
        Self::default()
    }

    /// 期末日を設定する。
    pub fn closing_on(mut self, closing_on: CalendarDate) -> Self {
        self.closing_on = Some(closing_on);
        self
    }

    /// 決算整理仕訳の取引日時を設定する。
    pub fn transacted_at(mut self, transacted_at: TransactionAt) -> Self {
        self.transacted_at = Some(transacted_at);
        self
    }

    /// 決算整理仕訳のコミット日時を設定する。
    pub fn committed_at(mut self, committed_at: CommittedAt) -> Self {
        self.committed_at = Some(committed_at);
        self
    }

    /// 利用者が手動で加える決算整理仕訳を追加する。自動算定される仕訳より
    /// 先に追記され、その残高は自動算定に反映される。
    pub fn adjust(mut self, entry: ValidatedJournalEntry) -> Self {
        self.manual_entries.push(entry);
        self
    }

    /// 期末商品棚卸高を設定する。
    pub fn merchandise_inventory(mut self, inventory: Amount) -> Self {
        self.merchandise_inventory = Some(inventory);
        self
    }

    /// 期末貯蔵品棚卸高を設定する。
    pub fn supplies_inventory(mut self, inventory: Amount) -> Self {
        self.supplies_inventory = Some(inventory);
        self
    }

    /// 売上債権ごとの貸倒見積率を設定する。
    pub fn doubtful_account_rate(mut self, account_id: AccountId, rate: Rate) -> Self {
        self.doubtful_account_rates.push((account_id, rate));
        self
    }

    /// 確定した法人税等の額を設定する。
    pub fn determined_income_taxes(mut self, amount: Amount) -> Self {
        self.determined_income_taxes = Some(amount);
        self
    }

    /// 決算の入力自体の違反を検出する。
    pub(crate) fn input_violations(&self) -> Vec<ClosingError> {
        let mut violations = Vec::new();

        if self.closing_on.is_none() {
            violations.push(ClosingError::MissingClosingOn);
        }

        if self.transacted_at.is_none() {
            violations.push(ClosingError::MissingTransactedAt);
        }

        if self.committed_at.is_none() {
            violations.push(ClosingError::MissingCommittedAt);
        }

        let mut seen_receivables: Vec<AccountId> = Vec::new();

        for (account_id, _) in &self.doubtful_account_rates {
            if !is_receivable(*account_id) {
                violations.push(ClosingError::DoubtfulAccountRateNotReceivable {
                    account_id: *account_id,
                });
            }

            if seen_receivables.contains(account_id) {
                violations.push(ClosingError::DuplicateDoubtfulAccountRate {
                    account_id: *account_id,
                });
            }

            seen_receivables.push(*account_id);
        }

        violations
    }

    /// 決算の入力を、算定に使う形で取り出す。
    pub(crate) fn into_inputs(self) -> ClosingInputs {
        ClosingInputs {
            closing_on: self.closing_on,
            transacted_at: self.transacted_at,
            committed_at: self.committed_at,
            manual_entries: self.manual_entries,
            merchandise_inventory: self.merchandise_inventory,
            supplies_inventory: self.supplies_inventory,
            doubtful_account_rates: self.doubtful_account_rates,
            determined_income_taxes: self.determined_income_taxes,
        }
    }
}

/// 算定に使う形に取り出した決算の入力。
pub(crate) struct ClosingInputs {
    pub(crate) closing_on: Option<CalendarDate>,
    pub(crate) transacted_at: Option<TransactionAt>,
    pub(crate) committed_at: Option<CommittedAt>,
    pub(crate) manual_entries: Vec<ValidatedJournalEntry>,
    pub(crate) merchandise_inventory: Option<Amount>,
    pub(crate) supplies_inventory: Option<Amount>,
    pub(crate) doubtful_account_rates: Vec<(AccountId, Rate)>,
    pub(crate) determined_income_taxes: Option<Amount>,
}

/// 売上債権（受取手形・電子記録債権・売掛金・クレジット売掛金）であるかどうか。
pub(crate) fn is_receivable(account_id: AccountId) -> bool {
    matches!(
        account_id,
        AccountId::NOTES_RECEIVABLE
            | AccountId::ELECTRONICALLY_RECORDED_MONETARY_CLAIMS
            | AccountId::ACCOUNTS_RECEIVABLE
            | AccountId::CREDIT_ACCOUNTS_RECEIVABLE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 期末日() -> CalendarDate {
        CalendarDate::new(2026, 12, 31).expect("有効な暦日である")
    }

    fn 取引日時() -> TransactionAt {
        TransactionAt::parse_rfc3339("2026-12-31T15:00:00Z").expect("RFC3339の日時である")
    }

    fn コミット日時() -> CommittedAt {
        CommittedAt::parse_rfc3339("2027-01-05T02:20:00Z").expect("RFC3339の日時である")
    }

    fn 見積率() -> Rate {
        Rate::new(5, 100).expect("分母は正である")
    }

    fn 必須の入力がそろった決算() -> Closing {
        Closing::new()
            .closing_on(期末日())
            .transacted_at(取引日時())
            .committed_at(コミット日時())
    }

    #[test]
    fn 必須の入力がそろった決算の受理() {
        assert!(必須の入力がそろった決算().input_violations().is_empty());
    }

    #[test]
    fn 必須の入力の欠落の違反() {
        assert_eq!(
            Closing::new().input_violations(),
            vec![
                ClosingError::MissingClosingOn,
                ClosingError::MissingTransactedAt,
                ClosingError::MissingCommittedAt,
            ]
        );
        assert_eq!(
            Closing::new()
                .closing_on(期末日())
                .transacted_at(取引日時())
                .input_violations(),
            vec![ClosingError::MissingCommittedAt]
        );
        assert_eq!(
            Closing::new()
                .closing_on(期末日())
                .committed_at(コミット日時())
                .input_violations(),
            vec![ClosingError::MissingTransactedAt]
        );
        assert_eq!(
            Closing::new()
                .transacted_at(取引日時())
                .committed_at(コミット日時())
                .input_violations(),
            vec![ClosingError::MissingClosingOn]
        );
    }

    #[test]
    fn 売上債権以外への見積率の違反() {
        let 違反 = 必須の入力がそろった決算()
            .doubtful_account_rate(AccountId::CASH, 見積率())
            .input_violations();

        assert_eq!(
            違反,
            vec![ClosingError::DoubtfulAccountRateNotReceivable {
                account_id: AccountId::CASH
            }]
        );
    }

    #[test]
    fn 同じ売上債権への見積率の重複の違反() {
        let 違反 = 必須の入力がそろった決算()
            .doubtful_account_rate(AccountId::ACCOUNTS_RECEIVABLE, 見積率())
            .doubtful_account_rate(AccountId::NOTES_RECEIVABLE, 見積率())
            .doubtful_account_rate(AccountId::ACCOUNTS_RECEIVABLE, 見積率())
            .input_violations();

        assert_eq!(
            違反,
            vec![ClosingError::DuplicateDoubtfulAccountRate {
                account_id: AccountId::ACCOUNTS_RECEIVABLE
            }]
        );
    }

    #[test]
    fn 違反はまとめて表示される() {
        let 違反 = ClosingErrors::from(Closing::new().input_violations());

        assert_eq!(
            違反.to_string(),
            "期末日が与えられていません\n決算整理仕訳の取引日時が与えられていません\n決算整理仕訳のコミット日時が与えられていません"
        );
    }
}
#[cfg(test)]
mod scenarios;
mod settlement;
pub use settlement::{ClosingBasis, ClosingPlan, ClosingRelease};
