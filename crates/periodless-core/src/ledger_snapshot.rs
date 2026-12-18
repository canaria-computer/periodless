use crate::ledger::JournalEntryRecord;
use crate::record_hash::RecordHash;

/// 台帳のスナップショット。作成した時点までの全仕訳レコードを記帳順に保持
/// する不変な値。
///
/// 作成後に台帳へ仕訳が追記されても内容は変わらない。保持するレコード列の
/// 末尾のレコードのハッシュ（レコードがなければ32バイトのゼロ）を識別子
/// として持ち、保持するレコード列が等しいスナップショット同士は等価で
/// ある。構築は [`crate::Ledger::snapshot`] 経由のみである。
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
/// let 仕訳 = JournalEntry::builder()
///     .transacted_at(TransactionAt::parse_rfc3339("2026-11-13T02:19:00Z")?)
///     .committed_at(CommittedAt::parse_rfc3339("2026-11-13T02:20:00Z")?)
///     .debit(現金, Amount::from_yen(3_500)?)
///     .credit(売上, Amount::from_yen(3_500)?)
///     .build()?;
///
/// let mut ledger = Ledger::new();
/// let record = ledger.append(仕訳)?;
/// let snapshot = ledger.snapshot();
///
/// assert_eq!(snapshot.records().len(), 1);
/// assert_eq!(snapshot.tip(), *record.record_hash());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerSnapshot {
    records: Vec<JournalEntryRecord>,
    tip: RecordHash,
}

impl LedgerSnapshot {
    /// 記帳順の全レコードからスナップショットを作る。末尾のレコードの
    /// ハッシュを識別子とする。
    pub(crate) fn of_records(records: Vec<JournalEntryRecord>) -> Self {
        let tip = records
            .last()
            .map(|record| *record.record_hash())
            .unwrap_or(RecordHash::GENESIS);

        Self { records, tip }
    }

    /// 作成した時点までの全レコード（記帳順）。
    pub fn records(&self) -> &[JournalEntryRecord] {
        &self.records
    }

    /// 保持するレコード列の末尾のレコードのハッシュ。レコードがなければ
    /// 32バイトのゼロ。
    pub fn tip(&self) -> RecordHash {
        self.tip
    }

    /// 保持するレコードの件数。
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// レコードを持たない場合に `true`。
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account_id::AccountId;
    use crate::amount::Amount;
    use crate::{CommittedAt, JournalEntry, Ledger, TransactionAt, ValidatedJournalEntry};

    const 現金: u64 = 0x1000_FFFF_0001_0000;
    const 売上: u64 = 0x5000_0000_0001_0000;

    fn 仕訳(分: u32, 円: i64) -> Result<ValidatedJournalEntry, Box<dyn std::error::Error>> {
        let 日時 = format!("2026-11-13T10:{分:02}:00Z");

        Ok(JournalEntry::builder()
            .transacted_at(TransactionAt::parse_rfc3339(&日時)?)
            .committed_at(CommittedAt::parse_rfc3339(&日時)?)
            .debit(AccountId::new(現金)?, Amount::from_yen(円)?)
            .credit(AccountId::new(売上)?, Amount::from_yen(円)?)
            .build()?)
    }

    fn 三件記帳した台帳() -> Result<Ledger, Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        ledger.append(仕訳(0, 3_500)?)?;
        ledger.append(仕訳(1, 1_000)?)?;
        ledger.append(仕訳(2, 2_000)?)?;

        Ok(ledger)
    }

    #[test]
    fn 作成時点までのレコードを保持する() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 三件記帳した台帳()?;
        let snapshot = ledger.snapshot();

        assert_eq!(snapshot.records(), ledger.records());
        assert_eq!(snapshot.records().len(), 3);
        assert_eq!(snapshot.len(), 3);
        assert!(!snapshot.is_empty());

        let 三件目 = snapshot
            .records()
            .last()
            .expect("スナップショットは3件のレコードを持つ");

        assert_eq!(snapshot.tip(), *三件目.record_hash());

        Ok(())
    }

    #[test]
    fn 追記後も内容が変わらない() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();

        ledger.append(仕訳(0, 3_500)?)?;
        ledger.append(仕訳(1, 1_000)?)?;

        let snapshot = ledger.snapshot();
        let 作成時の先頭 = snapshot
            .records()
            .first()
            .expect("スナップショットは2件のレコードを持つ")
            .clone();
        let 作成時の識別子 = snapshot.tip();

        ledger.append(仕訳(2, 2_000)?)?;

        assert_eq!(snapshot.records().len(), 2);
        assert_eq!(snapshot.tip(), 作成時の識別子);
        assert_eq!(snapshot.records().first(), Some(&作成時の先頭));
        assert_ne!(snapshot.tip(), ledger.snapshot().tip());

        Ok(())
    }

    #[test]
    fn 作成は台帳を変更しない() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 三件記帳した台帳()?;
        let 作成前のレコード = ledger.records().to_vec();

        let _ = ledger.snapshot();

        assert_eq!(ledger.records(), 作成前のレコード.as_slice());
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 空の台帳のスナップショット() {
        let snapshot = Ledger::new().snapshot();

        assert!(snapshot.records().is_empty());
        assert!(snapshot.is_empty());
        assert_eq!(snapshot.len(), 0);
        assert_eq!(snapshot.tip(), RecordHash::GENESIS);
    }

    #[test]
    fn 作成の決定性() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 三件記帳した台帳()?;

        assert_eq!(ledger.snapshot(), ledger.snapshot());

        Ok(())
    }
}
