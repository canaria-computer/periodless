use crate::account_id::AccountId;
use crate::amount::Amount;
use crate::general_ledger::is_debit_nature;
use crate::ledger_snapshot::LedgerSnapshot;
use core::fmt::{Display, Formatter, Result as FormatResult};
use std::collections::BTreeMap;

/// 残高試算表の生成に違反があったことを表すエラー。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialBalanceError {
    /// 合計や残高の算出が符号付き64bit整数の範囲を超えた。
    Overflow,
}

impl Display for TrialBalanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        match self {
            TrialBalanceError::Overflow => write!(
                formatter,
                "残高試算表の合計または残高の算出が符号付き64bit整数の範囲を超えています"
            ),
        }
    }
}

impl core::error::Error for TrialBalanceError {}

/// 残高試算表の行。転記が1件以上ある勘定科目ごとの借方合計・貸方合計・残高。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrialBalanceLine {
    account_id: AccountId,
    total_debit: Amount,
    total_credit: Amount,
    balance: i64,
}

impl TrialBalanceLine {
    /// この行の勘定科目ID。
    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    /// 借方転記の合計。
    pub fn total_debit(&self) -> Amount {
        self.total_debit
    }

    /// 貸方転記の合計。
    pub fn total_credit(&self) -> Amount {
        self.total_credit
    }

    /// 残高（1銭単位の符号付き）。
    ///
    /// 総勘定元帳の最終走査残高と同じ向きである。資産・費用（借方性質）は
    /// 借方合計から貸方合計を差し引き、負債・純資産・収益・評価勘定科目
    /// （貸方性質）は貸方合計から借方合計を差し引いた値であり、性質と逆の
    /// 残高もそのまま保持する。
    pub fn balance(&self) -> i64 {
        self.balance
    }
}

/// 残高試算表。台帳のスナップショットから導出する、勘定科目ごとの合計と
/// 残高の導出ビュー。
///
/// 転記が1件以上ある勘定科目ごとに行を持ち、行は勘定科目IDの昇順で並ぶ。
/// 保存された状態は持たず、同じスナップショットから常に同一の結果が得ら
/// れる。借方残高の合計と貸方残高の合計は一致する。
///
/// # Examples
///
/// ```
/// use periodless_core::{
///     AccountId, Amount, CommittedAt, JournalEntry, Ledger, TransactionAt, TrialBalance,
/// };
///
/// let 現金 = AccountId::new(0x1000_FFFF_0001_0000)?;
/// let 売上 = AccountId::new(0x5000_0000_0001_0000)?;
/// let 仕訳 = JournalEntry::builder()
///     .transacted_at(TransactionAt::parse_rfc3339("2026-11-13T02:19:00Z")?)
///     .committed_at(CommittedAt::parse_rfc3339("2026-11-13T02:20:00Z")?)
///     .debit(現金, Amount::from_yen(3_500)?)
///     .credit(売上, Amount::from_yen(3_500)?)
///     .build()?;
///
/// let mut ledger = Ledger::new();
/// ledger.append(仕訳)?;
/// let 残高試算表 = TrialBalance::of(&ledger.snapshot())?;
///
/// let 現金の行 = 残高試算表.line(&現金).expect("現金への転記がある");
///
/// assert_eq!(残高試算表.lines().len(), 2);
/// assert_eq!(現金の行.total_debit(), Amount::from_yen(3_500)?);
/// assert_eq!(現金の行.balance(), 350_000);
/// assert_eq!(残高試算表.debit_balance_total(), 残高試算表.credit_balance_total());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialBalance {
    lines: Vec<TrialBalanceLine>,
    debit_balance_total: i64,
    credit_balance_total: i64,
}

impl TrialBalance {
    /// 台帳のスナップショットが保持する全レコードから残高試算表を生成する。
    ///
    /// # Errors
    ///
    /// 合計や残高の算出が符号付き64bit整数の範囲を超える場合に
    /// [`TrialBalanceError::Overflow`] を返す。
    pub fn of(snapshot: &LedgerSnapshot) -> Result<Self, TrialBalanceError> {
        let mut totals = AccountTotals::default();

        for record in snapshot.records() {
            let journal_entry = record.journal_entry();

            for line in journal_entry.debits() {
                totals.post_debit(line.account_id(), line.amount())?;
            }

            for line in journal_entry.credits() {
                totals.post_credit(line.account_id(), line.amount())?;
            }
        }

        totals.into_trial_balance()
    }

    /// 全ての行（勘定科目ID昇順）。
    pub fn lines(&self) -> &[TrialBalanceLine] {
        &self.lines
    }

    /// 特定の勘定科目の行。転記が1件もない場合は `None`。
    pub fn line(&self, account_id: &AccountId) -> Option<&TrialBalanceLine> {
        self.lines
            .iter()
            .find(|line| line.account_id() == *account_id)
    }

    /// 借方残高の合計（1銭単位）。借方残高とは、借方合計が貸方合計を上回る
    /// 勘定科目の差額。
    pub fn debit_balance_total(&self) -> i64 {
        self.debit_balance_total
    }

    /// 貸方残高の合計（1銭単位）。貸方残高とは、貸方合計が借方合計を上回る
    /// 勘定科目の差額。
    pub fn credit_balance_total(&self) -> i64 {
        self.credit_balance_total
    }

    /// この残高試算表の各行の借方合計・貸方合計から、転記を累積するための
    /// 集計を組み立て直す。
    pub(crate) fn account_totals(&self) -> AccountTotals {
        AccountTotals {
            entries: self
                .lines
                .iter()
                .map(|line| {
                    (
                        line.account_id,
                        DebitAndCredit {
                            total_debit: line.total_debit,
                            total_credit: line.total_credit,
                        },
                    )
                })
                .collect(),
        }
    }
}

/// 勘定科目ごとの借方転記合計と貸方転記合計の集計。
///
/// 残高試算表を組み立てるための累積用の値であり、公開する導出ビューでは
/// ない。残高の符号の向きは総勘定元帳の最終走査残高と同じである。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AccountTotals {
    entries: BTreeMap<AccountId, DebitAndCredit>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct DebitAndCredit {
    total_debit: Amount,
    total_credit: Amount,
}

impl AccountTotals {
    /// 借方転記を加える。
    ///
    /// # Errors
    ///
    /// 借方合計が符号付き64bit整数の範囲を超える場合に
    /// [`TrialBalanceError::Overflow`] を返す。
    pub(crate) fn post_debit(
        &mut self,
        account_id: AccountId,
        amount: Amount,
    ) -> Result<(), TrialBalanceError> {
        self.post(account_id, amount, Amount::ZERO)
    }

    /// 貸方転記を加える。
    ///
    /// # Errors
    ///
    /// 貸方合計が符号付き64bit整数の範囲を超える場合に
    /// [`TrialBalanceError::Overflow`] を返す。
    pub(crate) fn post_credit(
        &mut self,
        account_id: AccountId,
        amount: Amount,
    ) -> Result<(), TrialBalanceError> {
        self.post(account_id, Amount::ZERO, amount)
    }

    fn post(
        &mut self,
        account_id: AccountId,
        debit: Amount,
        credit: Amount,
    ) -> Result<(), TrialBalanceError> {
        let entry = self.entries.entry(account_id).or_default();

        entry.total_debit = entry
            .total_debit
            .checked_add(debit)
            .map_err(|_| TrialBalanceError::Overflow)?;
        entry.total_credit = entry
            .total_credit
            .checked_add(credit)
            .map_err(|_| TrialBalanceError::Overflow)?;

        Ok(())
    }

    /// 勘定科目の残高（1銭単位の符号付き）。勘定区分の性質の向きで表し、
    /// 転記がなければ0。
    pub(crate) fn balance(&self, account_id: &AccountId) -> i64 {
        self.entries
            .get(account_id)
            .map(|entry| net_balance(account_id, entry))
            .unwrap_or(0)
    }

    /// 集計から残高試算表を組み立てる。
    ///
    /// # Errors
    ///
    /// 借方残高または貸方残高の合計が符号付き64bit整数の範囲を超える場合に
    /// [`TrialBalanceError::Overflow`] を返す。
    pub(crate) fn into_trial_balance(self) -> Result<TrialBalance, TrialBalanceError> {
        let mut lines = Vec::with_capacity(self.entries.len());
        let mut debit_balance_total = 0i64;
        let mut credit_balance_total = 0i64;

        for (account_id, entry) in self.entries {
            let net = entry
                .total_debit
                .as_sen()
                .checked_sub(entry.total_credit.as_sen())
                .ok_or(TrialBalanceError::Overflow)?;

            if net > 0 {
                debit_balance_total = debit_balance_total
                    .checked_add(net)
                    .ok_or(TrialBalanceError::Overflow)?;
            } else if net < 0 {
                credit_balance_total = credit_balance_total
                    .checked_sub(net)
                    .ok_or(TrialBalanceError::Overflow)?;
            }

            let balance = if is_debit_nature(account_id) {
                net
            } else {
                -net
            };

            lines.push(TrialBalanceLine {
                account_id,
                total_debit: entry.total_debit,
                total_credit: entry.total_credit,
                balance,
            });
        }

        Ok(TrialBalance {
            lines,
            debit_balance_total,
            credit_balance_total,
        })
    }
}

/// 勘定区分の性質の向きで表した残高。借方性質（資産・費用）は借方合計から
/// 貸方合計を差し引き、貸方性質は貸方合計から借方合計を差し引く。
fn net_balance(account_id: &AccountId, entry: &DebitAndCredit) -> i64 {
    let net = entry.total_debit.as_sen() - entry.total_credit.as_sen();

    if is_debit_nature(*account_id) {
        net
    } else {
        -net
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal_entry::ValidatedJournalEntry;
    use crate::{CommittedAt, JournalEntry, Ledger, TransactionAt};

    const 現金: u64 = 0x1000_FFFF_0001_0000;
    const 売上: u64 = 0x5000_0000_0001_0000;
    const 旅費交通費: u64 = 0x4000_0000_0006_0000;
    const 買掛金: u64 = 0x2000_EE00_0003_0000;
    const 仕入: u64 = 0x4000_0000_0001_0000;

    fn 勘定(id: u64) -> AccountId {
        AccountId::new(id).expect("定義済みの勘定科目IDである")
    }

    fn 円(yen: i64) -> Amount {
        Amount::from_yen(yen).expect("非負の金額である")
    }

    fn 銭(sen: i64) -> Amount {
        Amount::new(sen).expect("非負の金額である")
    }

    fn 仕訳(
        分: u32,
        debits: Vec<(u64, Amount)>,
        credits: Vec<(u64, Amount)>,
    ) -> Result<ValidatedJournalEntry, Box<dyn std::error::Error>> {
        let 日時 = format!("2026-11-13T10:{分:02}:00Z");

        let mut builder = JournalEntry::builder()
            .transacted_at(TransactionAt::parse_rfc3339(&日時)?)
            .committed_at(CommittedAt::parse_rfc3339(&日時)?);

        for (account, amount) in debits {
            builder = builder.debit(勘定(account), amount);
        }

        for (account, amount) in credits {
            builder = builder.credit(勘定(account), amount);
        }

        Ok(builder.build()?)
    }

    type 仕訳明細 = (Vec<(u64, i64)>, Vec<(u64, i64)>);
    fn 記帳する(
        ledger: &mut Ledger,
        entries: &[仕訳明細],
    ) -> Result<(), Box<dyn std::error::Error>> {
        for (index, (debits, credits)) in entries.iter().enumerate() {
            let 借方 = debits
                .iter()
                .map(|(account, yen)| (*account, 円(*yen)))
                .collect();
            let 貸方 = credits
                .iter()
                .map(|(account, yen)| (*account, 円(*yen)))
                .collect();

            ledger.append(仕訳(index as u32, 借方, 貸方)?)?;
        }

        Ok(())
    }

    #[test]
    fn 生成は台帳を変更しない() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(
            &mut ledger,
            &[
                (vec![(現金, 500)], vec![(売上, 500)]),
                (vec![(旅費交通費, 300)], vec![(現金, 300)]),
            ],
        )?;
        let 生成前のレコード = ledger.records().to_vec();

        let _ = TrialBalance::of(&ledger.snapshot())?;

        assert_eq!(ledger.records(), 生成前のレコード.as_slice());
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 生成の決定性() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(
            &mut ledger,
            &[
                (vec![(現金, 500)], vec![(売上, 500)]),
                (vec![(旅費交通費, 300)], vec![(現金, 300)]),
            ],
        )?;

        assert_eq!(
            TrialBalance::of(&ledger.snapshot())?,
            TrialBalance::of(&ledger.snapshot())?
        );

        Ok(())
    }

    #[test]
    fn 追記前後の再生成() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(&mut ledger, &[(vec![(現金, 500)], vec![(売上, 500)])])?;

        let 追記前 = TrialBalance::of(&ledger.snapshot())?;

        記帳する(&mut ledger, &[(vec![(旅費交通費, 300)], vec![(現金, 300)])])?;
        let 追記後 = TrialBalance::of(&ledger.snapshot())?;

        assert_eq!(追記前.lines().len(), 2);
        assert_eq!(
            追記前.line(&勘定(現金)).map(TrialBalanceLine::balance),
            Some(50_000)
        );
        assert_eq!(追記後.lines().len(), 3);
        assert_eq!(
            追記後.line(&勘定(現金)).map(TrialBalanceLine::balance),
            Some(20_000)
        );
        assert_eq!(
            追記後
                .line(&勘定(旅費交通費))
                .map(TrialBalanceLine::balance),
            Some(30_000)
        );

        Ok(())
    }

    #[test]
    fn 行の構成と並び順() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(
            &mut ledger,
            &[
                (vec![(現金, 500)], vec![(売上, 500)]),
                (vec![(旅費交通費, 300)], vec![(現金, 300)]),
            ],
        )?;

        let 残高試算表 = TrialBalance::of(&ledger.snapshot())?;
        let 行の勘定: Vec<AccountId> = 残高試算表
            .lines()
            .iter()
            .map(TrialBalanceLine::account_id)
            .collect();

        assert_eq!(行の勘定, vec![勘定(現金), 勘定(旅費交通費), 勘定(売上)]);

        let 現金の行 = 残高試算表.line(&勘定(現金)).expect("現金の行がある");

        assert_eq!(現金の行.total_debit(), 円(500));
        assert_eq!(現金の行.total_credit(), 円(300));
        assert_eq!(現金の行.balance(), 20_000);

        let 旅費の行 = 残高試算表
            .line(&勘定(旅費交通費))
            .expect("旅費交通費の行がある");

        assert_eq!(旅費の行.total_debit(), 円(300));
        assert_eq!(旅費の行.total_credit(), Amount::ZERO);
        assert_eq!(旅費の行.balance(), 30_000);

        let 売上の行 = 残高試算表.line(&勘定(売上)).expect("売上の行がある");

        assert_eq!(売上の行.total_debit(), Amount::ZERO);
        assert_eq!(売上の行.total_credit(), 円(500));
        assert_eq!(売上の行.balance(), 50_000);

        Ok(())
    }

    #[test]
    fn 転記のない勘定科目() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(&mut ledger, &[(vec![(現金, 500)], vec![(売上, 500)])])?;

        let 残高試算表 = TrialBalance::of(&ledger.snapshot())?;

        assert_eq!(残高試算表.line(&勘定(買掛金)), None);

        Ok(())
    }

    #[test]
    fn 借方性質と貸方性質の残高の向き() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(
            &mut ledger,
            &[
                (vec![(仕入, 100)], vec![(買掛金, 100)]),
                (vec![(買掛金, 60)], vec![(現金, 60)]),
            ],
        )?;

        let 残高試算表 = TrialBalance::of(&ledger.snapshot())?;
        let 買掛金の行 = 残高試算表.line(&勘定(買掛金)).expect("買掛金の行がある");

        assert_eq!(買掛金の行.total_debit(), 円(60));
        assert_eq!(買掛金の行.total_credit(), 円(100));
        assert_eq!(買掛金の行.balance(), 4_000);

        let 現金の行 = 残高試算表.line(&勘定(現金)).expect("現金の行がある");

        assert_eq!(現金の行.total_debit(), Amount::ZERO);
        assert_eq!(現金の行.total_credit(), 円(60));
        assert_eq!(現金の行.balance(), -6_000);

        let 仕入の行 = 残高試算表.line(&勘定(仕入)).expect("仕入の行がある");

        assert_eq!(仕入の行.balance(), 10_000);

        Ok(())
    }

    #[test]
    fn 合計の算術オーバーフロー() -> Result<(), Box<dyn std::error::Error>> {
        let 巨額 = i64::MAX / 2;
        let mut ledger = Ledger::new();

        for 分 in 0..3 {
            ledger.append(仕訳(分, vec![(現金, 銭(巨額))], vec![(売上, 銭(巨額))])?)?;
        }

        assert_eq!(
            TrialBalance::of(&ledger.snapshot()),
            Err(TrialBalanceError::Overflow)
        );

        Ok(())
    }

    #[test]
    fn 借方残高合計と貸方残高合計の一致() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(
            &mut ledger,
            &[
                (vec![(現金, 500)], vec![(売上, 500)]),
                (vec![(旅費交通費, 300)], vec![(現金, 300)]),
            ],
        )?;

        let 残高試算表 = TrialBalance::of(&ledger.snapshot())?;

        assert_eq!(残高試算表.debit_balance_total(), 50_000);
        assert_eq!(残高試算表.credit_balance_total(), 50_000);

        Ok(())
    }

    #[test]
    fn 空の台帳の残高試算表は行を持たない() -> Result<(), Box<dyn std::error::Error>> {
        let 残高試算表 = TrialBalance::of(&Ledger::new().snapshot())?;

        assert!(残高試算表.lines().is_empty());
        assert_eq!(残高試算表.debit_balance_total(), 0);
        assert_eq!(残高試算表.credit_balance_total(), 0);

        Ok(())
    }

    #[test]
    fn 残高試算表から組み立て直した集計は同じ残高を返す() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut ledger = Ledger::new();
        記帳する(
            &mut ledger,
            &[
                (vec![(現金, 500)], vec![(売上, 500)]),
                (vec![(旅費交通費, 300)], vec![(現金, 300)]),
            ],
        )?;

        let 残高試算表 = TrialBalance::of(&ledger.snapshot())?;
        let 集計 = 残高試算表.account_totals();

        assert_eq!(集計.balance(&勘定(現金)), 20_000);
        assert_eq!(集計.balance(&勘定(買掛金)), 0);
        assert_eq!(集計.into_trial_balance()?, 残高試算表);

        Ok(())
    }
}
