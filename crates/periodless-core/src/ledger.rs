use crate::account_id::AccountId;
use crate::journal_entry::{JournalEntry, ValidatedJournalEntry};
use crate::ledger_snapshot::LedgerSnapshot;
use crate::record_hash::{RecordHash, RecordHashParts, record_hash_of};
use crate::supplement::{BasisReference, Supplement};
use core::fmt::{Display, Formatter, Result as FormatResult};

/// 台帳への追記に違反があったことを表すエラー。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerError {
    /// 追記する仕訳のコミット日時が、直近に記録された仕訳のコミット日時より前である。
    CommitTimeRegression,
    /// 保持するレコード列のハッシュチェーンが切れている、または内容が改変されている。
    BrokenChain { index: usize },
    /// 保持するレコードの明細列が正規化順でない（順序が改変されている）。
    LinesNotNormalized { index: usize },
    /// 基準への記帳の参照の参照先が、台帳がその時点で保持する仕訳レコードのいずれにも一致しない。
    UnresolvedBasis {
        record_hash: RecordHash,
        position: u32,
    },
    /// 基準への記帳の参照の参照先の位置に、償却の基準も認識の基準もない。
    BasisNotFound {
        record_hash: RecordHash,
        position: u32,
    },
    /// 基準への記帳の参照を持つ仕訳が、基準に対応する損益勘定の明細を2行以上持つ。
    ProfitAndLossLineMismatch {
        record_hash: RecordHash,
        position: u32,
        account_id: AccountId,
        line_count: usize,
    },
}

impl Display for LedgerError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        match self {
            LedgerError::CommitTimeRegression => write!(
                formatter,
                "コミット日時が直近に記録された仕訳より前であるため追記できません"
            ),
            LedgerError::BrokenChain { index } => write!(
                formatter,
                "{}件目のレコードでハッシュチェーンが壊れています（改変の可能性があります）",
                index + 1
            ),
            LedgerError::LinesNotNormalized { index } => write!(
                formatter,
                "{}件目のレコードの明細列が正規化順ではありません（改変の可能性があります）",
                index + 1
            ),
            LedgerError::UnresolvedBasis {
                record_hash,
                position,
            } => write!(
                formatter,
                "基準への記帳の参照（レコード {record_hash} の附随情報の位置 {position}）が、台帳のどの仕訳レコードにも解決できません"
            ),
            LedgerError::BasisNotFound {
                record_hash,
                position,
            } => write!(
                formatter,
                "レコード {record_hash} の附随情報の位置 {position} には基準がありません"
            ),
            LedgerError::ProfitAndLossLineMismatch {
                record_hash,
                position,
                account_id,
                line_count,
            } => write!(
                formatter,
                "基準への記帳の参照（レコード {record_hash} の附随情報の位置 {position}）に対応する損益勘定 {:#018x} の明細が2行以上あります（{line_count}行）",
                account_id.as_u64()
            ),
        }
    }
}

impl core::error::Error for LedgerError {}

/// 台帳へ追記済みの仕訳レコード。
///
/// 検証済みの [`JournalEntry`]、前レコードのハッシュ値、および両者から計算
/// したレコードハッシュを持つ。構築は [`Ledger::append`] 経由のみであり、
/// ハッシュ値を直接設定する手段は公開しない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalEntryRecord {
    journal_entry: JournalEntry,
    previous_record_hash: RecordHash,
    record_hash: RecordHash,
}

impl JournalEntryRecord {
    /// 追記済みの仕訳。
    pub fn journal_entry(&self) -> &JournalEntry {
        &self.journal_entry
    }

    /// 前レコードのハッシュ値。最初のレコードでは32バイトのゼロ（[`RecordHash::GENESIS`]）。
    pub fn previous_record_hash(&self) -> &RecordHash {
        &self.previous_record_hash
    }

    /// このレコードのハッシュ値。
    pub fn record_hash(&self) -> &RecordHash {
        &self.record_hash
    }
}

/// 追記専用の仕訳台帳。
///
/// インメモリの追記専用コレクションであり、記帳済みの仕訳を変更または削除する
/// 操作は提供しない。追記時にコミット日時の単調性（直近のレコードと等しいか
/// 増加であること）を検証し、前レコードハッシュを設定してレコードハッシュを
/// 計算する。[`Ledger::verify`] は保持する全レコードのハッシュを再計算し、
/// 連鎖と正規化順を確認して改変を検出する。
///
/// # Examples
///
/// ```
/// use periodless_core::{
///     AccountId, Amount, CommittedAt, JournalEntry, Ledger, TransactionAt,
/// };
///
/// let 現金 = AccountId::new(0x1000_FFFF_0001_0000)?;
/// let 売上 = AccountId::new(0x5000_0000_0001_0000)?;
///
/// let 仕訳 = JournalEntry::builder()
///     .transacted_at(TransactionAt::parse_rfc3339("2026-11-13T02:19:00Z")?)
///     .committed_at(CommittedAt::parse_rfc3339("2026-11-13T02:20:00Z")?)
///     .debit(現金, Amount::from_yen(3_500)?)
///     .credit(売上, Amount::from_yen(3_500)?)
///     .build()?;
///
/// let mut ledger = Ledger::new();
/// let record = ledger.append(仕訳)?;
///
/// assert_eq!(ledger.records().len(), 1);
/// assert_eq!(record.previous_record_hash(), &periodless_core::RecordHash::GENESIS);
/// assert!(ledger.verify().is_ok());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    records: Vec<JournalEntryRecord>,
}

impl Ledger {
    /// 空の台帳を返す。
    pub fn new() -> Self {
        Self::default()
    }

    /// 検証済みの仕訳を追記する。
    ///
    /// コミット日時が直近に記録された仕訳のコミット日時より前である場合は
    /// 追記を拒否する。等しい場合は受理し、順序は到達順序による。基準への
    /// 記帳の参照を持つ仕訳は、参照ごとに、参照先のレコードが台帳にあること、
    /// 参照先の位置が償却の基準または認識の基準であること、追記する仕訳がその
    /// 基準に対応する損益勘定（償却の基準では減価償却費、認識の基準では対応する
    /// 費用・収益の勘定科目）の明細を2行以上持たないことを検証する。損益勘定の
    /// 明細を持たない記帳（経過勘定の残高を現金で精算する仕訳など）では、参照は
    /// その記帳がどの基準に関するものかを示す説明として働く。
    ///
    /// # Errors
    ///
    /// コミット日時が直近のレコードより前である場合に
    /// [`LedgerError::CommitTimeRegression`] を、基準への記帳の参照が基準に
    /// 解決できない場合に [`LedgerError::UnresolvedBasis`] ・
    /// [`LedgerError::BasisNotFound`] を、基準に対応する損益勘定の明細が
    /// 2行以上ある場合に [`LedgerError::ProfitAndLossLineMismatch`]
    /// を返す。いずれの場合もその仕訳は記録されない。
    pub fn append(
        &mut self,
        validated: ValidatedJournalEntry,
    ) -> Result<JournalEntryRecord, LedgerError> {
        let journal_entry = validated.into_journal_entry();

        if let Some(latest) = self.records.last()
            && journal_entry.committed_at() < latest.journal_entry().committed_at()
        {
            return Err(LedgerError::CommitTimeRegression);
        }

        if let Some(error) = self.find_basis_posting_violation(&journal_entry) {
            return Err(error);
        }

        let previous_record_hash = self
            .records
            .last()
            .map(|latest| *latest.record_hash())
            .unwrap_or(RecordHash::GENESIS);

        let record_hash = record_hash_of(&RecordHashParts {
            transaction_at: journal_entry.transaction_at(),
            committed_at: journal_entry.committed_at(),
            debits: journal_entry.debits(),
            credits: journal_entry.credits(),
            memo: journal_entry.memo(),
            supplements: journal_entry.supplements(),
            previous_record_hash: &previous_record_hash,
        });

        let record = JournalEntryRecord {
            journal_entry,
            previous_record_hash,
            record_hash,
        };

        self.records.push(record.clone());

        Ok(record)
    }

    /// 保持する全レコードのハッシュを再計算し、連鎖と正規化順を確認する。
    ///
    /// # Errors
    ///
    /// 前レコードハッシュが連鎖と一致しない、または再計算したレコードハッシュが
    /// 保持しているハッシュと一致しない場合に [`LedgerError::BrokenChain`]、
    /// 明細列が正規化順でない場合に [`LedgerError::LinesNotNormalized`] を返す。
    pub fn verify(&self) -> Result<(), LedgerError> {
        let mut previous_record_hash = RecordHash::GENESIS;

        for (index, record) in self.records.iter().enumerate() {
            if record.previous_record_hash != previous_record_hash {
                return Err(LedgerError::BrokenChain { index });
            }

            if !record.journal_entry.has_normalized_lines() {
                return Err(LedgerError::LinesNotNormalized { index });
            }

            let recomputed = record_hash_of(&RecordHashParts {
                transaction_at: record.journal_entry.transaction_at(),
                committed_at: record.journal_entry.committed_at(),
                debits: record.journal_entry.debits(),
                credits: record.journal_entry.credits(),
                memo: record.journal_entry.memo(),
                supplements: record.journal_entry.supplements(),
                previous_record_hash: &record.previous_record_hash,
            });

            if recomputed != record.record_hash {
                return Err(LedgerError::BrokenChain { index });
            }

            previous_record_hash = record.record_hash;
        }

        Ok(())
    }

    /// 保持する全レコード（記帳順）。
    pub fn records(&self) -> &[JournalEntryRecord] {
        &self.records
    }

    /// 現在の末尾までの台帳のスナップショットを作成する。
    ///
    /// 作成した時点までの全レコードの不変な複製を返す。作成は台帳を変更
    /// しない。
    pub fn snapshot(&self) -> LedgerSnapshot {
        LedgerSnapshot::of_records(self.records.clone())
    }

    /// 追記する仕訳の基準への記帳の参照を検証し、最初に満たさないものを返す。
    ///
    /// 台帳はレコードを先頭から走査して参照先を探す。
    fn find_basis_posting_violation(&self, journal_entry: &JournalEntry) -> Option<LedgerError> {
        for supplement in journal_entry.supplements() {
            let Supplement::BasisPosting(posting) = supplement else {
                continue;
            };

            let basis = posting.basis();

            let profit_and_loss_account = match self.resolve_basis(basis) {
                Ok(account_id) => account_id,
                Err(error) => return Some(error),
            };

            let line_count = journal_entry
                .debits()
                .iter()
                .chain(journal_entry.credits())
                .filter(|line| line.account_id() == profit_and_loss_account)
                .count();

            if line_count > 1 {
                return Some(LedgerError::ProfitAndLossLineMismatch {
                    record_hash: basis.record_hash(),
                    position: basis.position(),
                    account_id: profit_and_loss_account,
                    line_count,
                });
            }
        }

        None
    }

    /// 基準の参照を解決し、参照先の基準に対応する損益勘定を返す。
    fn resolve_basis(&self, basis: BasisReference) -> Result<AccountId, LedgerError> {
        let not_found = || LedgerError::BasisNotFound {
            record_hash: basis.record_hash(),
            position: basis.position(),
        };

        let record = self
            .records
            .iter()
            .find(|record| *record.record_hash() == basis.record_hash())
            .ok_or(LedgerError::UnresolvedBasis {
                record_hash: basis.record_hash(),
                position: basis.position(),
            })?;

        let position = usize::try_from(basis.position()).map_err(|_| not_found())?;

        record
            .journal_entry()
            .supplements()
            .get(position)
            .and_then(Supplement::profit_and_loss_account)
            .ok_or_else(not_found)
    }
}

use crate::{Closing, ClosingBasis, ClosingErrors, ClosingPlan, ClosingRelease};
impl Ledger {
    pub(crate) fn from_snapshot(snapshot: &LedgerSnapshot) -> Self {
        Self {
            records: snapshot.records().to_vec(),
        }
    }

    /// 決算整理仕訳を一括検証して追記する。
    ///
    /// # Examples
    ///
    /// ```
    /// use periodless_core::*;
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let mut ledger = Ledger::new();
    /// let equipment = AccountId::new(0x1000_3F00_0018_0000)?;
    /// let cash = AccountId::new(0x1000_FFFF_0001_0000)?;
    /// let cost = Amount::from_yen(240_000)?;
    /// let basis = FixedAssetBasis::new(equipment, CalendarDate::new(2026, 7, 1)?, 24);
    /// ledger.append(JournalEntry::builder()
    ///     .transacted_at(TransactionAt::parse_rfc3339("2026-07-01T00:00:00Z")?)
    ///     .committed_at(CommittedAt::parse_rfc3339("2026-07-01T00:00:00Z")?)
    ///     .debit(equipment, cost).credit(cash, cost)
    ///     .supplement(Supplement::FixedAssetBasis(basis)).build()?)?;
    /// let release = ledger.close(Closing::new()
    ///     .closing_on(CalendarDate::new(2026, 12, 31)?)
    ///     .transacted_at(TransactionAt::parse_rfc3339("2026-12-31T00:00:00Z")?)
    ///     .committed_at(CommittedAt::parse_rfc3339("2027-01-10T00:00:00Z")?))?;
    /// assert_eq!(release.records.len(), 1);
    /// assert_eq!(release.tip, ledger.snapshot().tip());
    /// # Ok(())
    /// # }
    /// ```
    pub fn close(&mut self, closing: Closing) -> Result<ClosingRelease, ClosingErrors> {
        let basis = ClosingBasis::of(&self.snapshot())?;
        let ClosingPlan {
            closing_on,
            before,
            after,
            records,
        } = basis.plan(closing)?;
        let tip = records.last().map_or(basis.tip(), |r| *r.record_hash());
        self.records.extend_from_slice(&records);
        Ok(ClosingRelease {
            closing_on,
            before,
            after,
            records,
            tip,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account_id::AccountId;
    use crate::amount::Amount;
    use crate::supplement::{
        AccrualBasis, AccrualConvention, BasisPosting, BasisReference, PeriodLength,
        RecognitionSchedule, Supplement,
    };
    use crate::{CalendarDate, CommittedAt, Rate, TransactionAt};

    const 現金: u64 = 0x1000_FFFF_0001_0000;
    const 売上: u64 = 0x5000_0000_0001_0000;
    const 雑収入: u64 = 0x5000_0000_0002_0000;
    const 支払保険料: u64 = 0x4000_0000_000B_0000;
    const 前払費用: u64 = 0x1000_9F00_000C_0000;
    const 普通預金: u64 = 0x1000_FE00_0003_0000;
    const 借入金: u64 = 0x2000_CF00_0005_0000;
    const 未払費用: u64 = 0x2000_AF00_0008_0000;
    const 支払利息: u64 = 0x4000_0000_0012_0000;

    fn 仕訳(
        transaction_at: &str,
        committed_at: &str,
        debits: Vec<(u64, i64)>,
        credits: Vec<(u64, i64)>,
    ) -> Result<ValidatedJournalEntry, Box<dyn std::error::Error>> {
        let mut builder = JournalEntry::builder()
            .transacted_at(TransactionAt::parse_rfc3339(transaction_at)?)
            .committed_at(CommittedAt::parse_rfc3339(committed_at)?);

        for (account, yen) in debits {
            builder = builder.debit(AccountId::new(account)?, Amount::from_yen(yen)?);
        }

        for (account, yen) in credits {
            builder = builder.credit(AccountId::new(account)?, Amount::from_yen(yen)?);
        }

        Ok(builder.build()?)
    }

    #[test]
    fn 最初のレコードの前レコードハッシュはジェネシスである()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        let record = ledger.append(仕訳(
            "2026-11-13T02:19:00Z",
            "2026-11-13T02:20:00Z",
            vec![(現金, 3_500)],
            vec![(売上, 3_500)],
        )?)?;

        assert_eq!(record.previous_record_hash(), &RecordHash::GENESIS);
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 二件目以降の前レコードハッシュは直近のレコードハッシュである()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        let 一件目 = ledger.append(仕訳(
            "2026-11-13T02:19:00Z",
            "2026-11-13T02:20:00Z",
            vec![(現金, 3_500)],
            vec![(売上, 3_500)],
        )?)?;
        let 二件目 = ledger.append(仕訳(
            "2026-11-13T03:19:00Z",
            "2026-11-13T03:20:00Z",
            vec![(現金, 1_000)],
            vec![(雑収入, 1_000)],
        )?)?;

        assert_eq!(二件目.previous_record_hash(), 一件目.record_hash());
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 過去のコミット日時を持つ仕訳は拒否される() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        ledger.append(仕訳(
            "2026-11-13T02:19:00Z",
            "2026-11-13T05:00:00Z",
            vec![(現金, 3_500)],
            vec![(売上, 3_500)],
        )?)?;

        let 検証結果 = ledger.append(仕訳(
            "2026-11-13T06:19:00Z",
            "2026-11-13T04:59:59.999Z",
            vec![(現金, 1_000)],
            vec![(売上, 1_000)],
        )?);

        assert_eq!(
            検証結果.expect_err("過去のコミット日時は拒否される"),
            LedgerError::CommitTimeRegression
        );
        assert_eq!(ledger.records().len(), 1);

        Ok(())
    }

    #[test]
    fn 等しいコミット日時の仕訳は受理される() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        ledger.append(仕訳(
            "2026-11-13T02:19:00Z",
            "2026-11-13T05:00:00Z",
            vec![(現金, 3_500)],
            vec![(売上, 3_500)],
        )?)?;
        ledger.append(仕訳(
            "2026-11-13T02:25:00Z",
            "2026-11-13T05:00:00Z",
            vec![(現金, 1_000)],
            vec![(売上, 1_000)],
        )?)?;

        assert_eq!(ledger.records().len(), 2);
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 過去の取引日時を持つ仕訳は受理される() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        ledger.append(仕訳(
            "2026-11-13T10:00:00Z",
            "2026-11-13T11:00:00Z",
            vec![(現金, 3_500)],
            vec![(売上, 3_500)],
        )?)?;
        ledger.append(仕訳(
            "2001-01-01T00:00:00Z",
            "2026-11-13T12:00:00Z",
            vec![(現金, 1_000)],
            vec![(売上, 1_000)],
        )?)?;

        assert_eq!(ledger.records().len(), 2);

        Ok(())
    }

    #[test]
    fn 明細順序が改変された場合は検証が失敗する() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        ledger.append(仕訳(
            "2026-11-13T02:19:00Z",
            "2026-11-13T02:20:00Z",
            vec![(現金, 1_000), (0x1000_4000_0017_0000, 9_000)],
            vec![(売上, 5_000), (雑収入, 5_000)],
        )?)?;

        if let Some(record) = ledger.records.last_mut() {
            record.journal_entry.swap_lines_for_test();
        }

        assert_eq!(
            ledger.verify(),
            Err(LedgerError::LinesNotNormalized { index: 0 })
        );

        Ok(())
    }

    #[test]
    fn レコードの内容が改変された場合は検証が失敗する() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        ledger.append(仕訳(
            "2026-11-13T02:19:00Z",
            "2026-11-13T02:20:00Z",
            vec![(現金, 3_500)],
            vec![(売上, 3_500)],
        )?)?;
        ledger.append(仕訳(
            "2026-11-13T03:19:00Z",
            "2026-11-13T03:20:00Z",
            vec![(現金, 1_000)],
            vec![(雑収入, 1_000)],
        )?)?;

        if let Some(record) = ledger.records.first_mut() {
            record.journal_entry.replace_first_debit_for_test();
        }

        assert_eq!(ledger.verify(), Err(LedgerError::BrokenChain { index: 0 }));

        Ok(())
    }

    #[test]
    fn 側内の順序のみが異なる仕訳は同一のレコードハッシュになる()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        let 一件目 = ledger.append(仕訳(
            "2026-11-13T02:19:00Z",
            "2026-11-13T02:20:00Z",
            vec![(現金, 1_000), (0x1000_4000_0017_0000, 9_000)],
            vec![(売上, 5_000), (雑収入, 5_000)],
        )?)?;

        let mut 別の台帳 = Ledger::new();
        let 別の記述の一件目 = 別の台帳.append(仕訳(
            "2026-11-13T02:19:00Z",
            "2026-11-13T02:20:00Z",
            vec![(0x1000_4000_0017_0000, 9_000), (現金, 1_000)],
            vec![(雑収入, 5_000), (売上, 5_000)],
        )?)?;

        assert_eq!(一件目.record_hash(), 別の記述の一件目.record_hash());

        Ok(())
    }

    fn 基準付きの仕訳(
        committed_at: &str,
        debits: Vec<(u64, i64)>,
        credits: Vec<(u64, i64)>,
        supplements: Vec<Supplement>,
    ) -> Result<ValidatedJournalEntry, Box<dyn std::error::Error>> {
        let mut builder = JournalEntry::builder()
            .transacted_at(TransactionAt::parse_rfc3339("2026-11-13T02:19:00Z")?)
            .committed_at(CommittedAt::parse_rfc3339(committed_at)?);

        for (account, yen) in debits {
            builder = builder.debit(AccountId::new(account)?, Amount::from_yen(yen)?);
        }

        for (account, yen) in credits {
            builder = builder.credit(AccountId::new(account)?, Amount::from_yen(yen)?);
        }

        for supplement in supplements {
            builder = builder.supplement(supplement);
        }

        Ok(builder.build()?)
    }

    fn 保険料の支払() -> Result<ValidatedJournalEntry, Box<dyn std::error::Error>> {
        基準付きの仕訳(
            "2026-07-10T02:20:00Z",
            vec![(支払保険料, 120_000)],
            vec![(現金, 120_000)],
            vec![Supplement::AccrualBasis(AccrualBasis::new(
                AccountId::new(前払費用)?,
                AccountId::new(支払保険料)?,
                RecognitionSchedule::EvenlyOverPeriod {
                    amount: Amount::from_yen(120_000)?,
                    start_on: CalendarDate::parse("2026-07-10")?,
                    length: PeriodLength::Months(12),
                },
            ))],
        )
    }

    fn 前払費用への振替(
        committed_at: &str,
        supplement: Supplement,
    ) -> Result<ValidatedJournalEntry, Box<dyn std::error::Error>> {
        基準付きの仕訳(
            committed_at,
            vec![(前払費用, 60_000)],
            vec![(支払保険料, 60_000)],
            vec![supplement],
        )
    }

    #[test]
    fn 参照先が追記済みの基準である場合の受理() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        let 支払 = ledger.append(保険料の支払()?)?;

        let 振替 = 前払費用への振替(
            "2027-01-05T02:20:00Z",
            Supplement::BasisPosting(BasisPosting::new(BasisReference::new(
                *支払.record_hash(),
                0,
            ))),
        )?;

        assert!(ledger.append(振替).is_ok());
        assert_eq!(ledger.records().len(), 2);
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 台帳にないレコードを参照する場合の拒否() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        ledger.append(保険料の支払()?)?;

        let 解決できない = 前払費用への振替(
            "2027-01-05T02:20:00Z",
            Supplement::BasisPosting(BasisPosting::new(BasisReference::new(
                RecordHash::GENESIS,
                0,
            ))),
        )?;

        assert_eq!(
            ledger.append(解決できない),
            Err(LedgerError::UnresolvedBasis {
                record_hash: RecordHash::GENESIS,
                position: 0,
            })
        );
        assert_eq!(ledger.records().len(), 1);

        Ok(())
    }

    #[test]
    fn 基準でない位置を参照する場合の拒否() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        let 支払 = ledger.append(保険料の支払()?)?;
        let 振替 = ledger.append(前払費用への振替(
            "2027-01-05T02:20:00Z",
            Supplement::BasisPosting(BasisPosting::new(BasisReference::new(
                *支払.record_hash(),
                0,
            ))),
        )?)?;

        let 基準でない位置 = 前払費用への振替(
            "2027-01-06T02:20:00Z",
            Supplement::BasisPosting(BasisPosting::new(BasisReference::new(
                *振替.record_hash(),
                0,
            ))),
        )?;

        assert_eq!(
            ledger.append(基準でない位置),
            Err(LedgerError::BasisNotFound {
                record_hash: *振替.record_hash(),
                position: 0,
            })
        );
        assert_eq!(ledger.records().len(), 2);

        let 存在しない位置 = 前払費用への振替(
            "2027-01-06T02:20:00Z",
            Supplement::BasisPosting(BasisPosting::new(BasisReference::new(
                *支払.record_hash(),
                1,
            ))),
        )?;

        assert_eq!(
            ledger.append(存在しない位置),
            Err(LedgerError::BasisNotFound {
                record_hash: *支払.record_hash(),
                position: 1,
            })
        );
        assert_eq!(ledger.records().len(), 2);

        Ok(())
    }

    fn 借入() -> Result<ValidatedJournalEntry, Box<dyn std::error::Error>> {
        基準付きの仕訳(
            "2026-04-01T02:20:00Z",
            vec![(普通預金, 1_000_000)],
            vec![(借入金, 1_000_000)],
            vec![Supplement::AccrualBasis(AccrualBasis::new(
                AccountId::new(未払費用)?,
                AccountId::new(支払利息)?,
                RecognitionSchedule::Interest {
                    principal: Amount::from_yen(1_000_000)?,
                    annual_rate: Rate::new(6, 100)?,
                    start_on: CalendarDate::parse("2026-04-01")?,
                    convention: AccrualConvention::ByMonths,
                },
            ))],
        )
    }

    #[test]
    fn 基準に対応する損益勘定を持たない記帳の受理() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        let 融資 = ledger.append(借入()?)?;

        let 未払費用の支払 = 基準付きの仕訳(
            "2027-05-10T02:20:00Z",
            vec![(未払費用, 60_000)],
            vec![(現金, 60_000)],
            vec![Supplement::BasisPosting(BasisPosting::new(
                BasisReference::new(*融資.record_hash(), 0),
            ))],
        )?;

        assert!(ledger.append(未払費用の支払).is_ok());
        assert_eq!(ledger.records().len(), 2);
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 基準に対応する損益勘定が両側にある仕訳の拒否() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        let 支払 = ledger.append(保険料の支払()?)?;

        let 両側にある = 基準付きの仕訳(
            "2027-01-05T02:20:00Z",
            vec![(前払費用, 60_000), (支払保険料, 10_000)],
            vec![(支払保険料, 70_000)],
            vec![Supplement::BasisPosting(BasisPosting::new(
                BasisReference::new(*支払.record_hash(), 0),
            ))],
        )?;

        assert_eq!(
            ledger.append(両側にある),
            Err(LedgerError::ProfitAndLossLineMismatch {
                record_hash: *支払.record_hash(),
                position: 0,
                account_id: AccountId::new(支払保険料)?,
                line_count: 2,
            })
        );
        assert_eq!(ledger.records().len(), 1);

        Ok(())
    }

    #[test]
    fn 参照の検証はコミット日時の単調性より後に行われること()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        ledger.append(保険料の支払()?)?;

        let 遡る = 前払費用への振替(
            "2026-01-05T02:20:00Z",
            Supplement::BasisPosting(BasisPosting::new(BasisReference::new(
                RecordHash::GENESIS,
                0,
            ))),
        )?;

        assert_eq!(ledger.append(遡る), Err(LedgerError::CommitTimeRegression));
        assert_eq!(ledger.records().len(), 1);

        Ok(())
    }
}
