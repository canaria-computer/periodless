use crate::TransactionAt;
use crate::account_id::AccountId;
use crate::amount::Amount;
use crate::ledger::Ledger;
use crate::record_hash::RecordHash;
use core::fmt::{Display, Formatter, Result as FormatResult};
use std::collections::BTreeMap;

/// 総勘定元帳の生成に違反があったことを表すエラー。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneralLedgerError {
    /// 走査残高または合計の算出が符号付き64bit整数の範囲を超えた。
    BalanceOverflow,
}

impl Display for GeneralLedgerError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        match self {
            GeneralLedgerError::BalanceOverflow => write!(
                formatter,
                "走査残高または合計の算出が符号付き64bit整数の範囲を超えています"
            ),
        }
    }
}

impl core::error::Error for GeneralLedgerError {}

/// 転記行の借方・貸方の区別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LedgerPostingSide {
    /// 借方への転記。
    Debit,
    /// 貸方への転記。
    Credit,
}

/// 総勘定元帳の転記行。元の仕訳レコードの明細一件に対応する。
///
/// 取引ID（仕丁）として、転記元の仕訳レコードのレコードハッシュ
/// （[`RecordHash`]）をそのまま保持する。これにより、各転記行から元の仕訳
/// レコードを一意に逆参照できる。
///
/// 走査残高は、所属する勘定ページの先頭から当該転記行までを勘定区分の性質に
/// 応じて累積した1銭単位の符号付きの値である。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedgerPosting {
    transaction_at: TransactionAt,
    transaction_id: RecordHash,
    side: LedgerPostingSide,
    amount: Amount,
    running_balance: i64,
}

impl LedgerPosting {
    /// 取引日時。
    pub fn transaction_at(&self) -> TransactionAt {
        self.transaction_at
    }

    /// 取引ID（仕丁）。転記元の仕訳レコードのレコードハッシュ。
    pub fn transaction_id(&self) -> RecordHash {
        self.transaction_id
    }

    /// 借方・貸方の区別。
    pub fn side(&self) -> LedgerPostingSide {
        self.side
    }

    /// 金額。
    pub fn amount(&self) -> Amount {
        self.amount
    }

    /// 走査残高（1銭単位の符号付き）。
    ///
    /// 勘定ページの先頭から当該転記行までを累積した値であり、勘定区分の性質に
    /// よって符号の向きが定まる。性質と逆の残高もそのまま保持する。
    pub fn running_balance(&self) -> i64 {
        self.running_balance
    }
}

/// 総勘定元帳の勘定ページ。一つの勘定科目への転記の記帳順な列。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountLedgerPage {
    account_id: AccountId,
    postings: Vec<LedgerPosting>,
    total_debit: Amount,
    total_credit: Amount,
    closing_balance: i64,
}

impl AccountLedgerPage {
    /// このページの勘定科目ID。
    pub fn account_id(&self) -> AccountId {
        self.account_id
    }

    /// 転記行の列（記帳順）。
    pub fn postings(&self) -> &[LedgerPosting] {
        &self.postings
    }

    /// 借方転記の合計。
    pub fn total_debit(&self) -> Amount {
        self.total_debit
    }

    /// 貸方転記の合計。
    pub fn total_credit(&self) -> Amount {
        self.total_credit
    }

    /// 最終走査残高（1銭単位の符号付き）。転記が一件もない場合は0。
    pub fn closing_balance(&self) -> i64 {
        self.closing_balance
    }
}

/// 総勘定元帳。台帳の全レコードから要求時に計算される導出ビュー。
///
/// 総勘定元帳は保存された状態ではなく、台帳（[`Ledger`]）の全レコードから
/// [`GeneralLedger::of`] で計算される値オブジェクトである。生成操作は台帳を
/// 変更しない。同一の台帳内容からは常に同一の総勘定元帳が得られる。
///
/// 各勘定ページの走査残高は、勘定区分の性質に応じた符号付きの値である
/// （借方性質: 資産・費用は借方累積から貸方累積を差し引き、貸方性質:
/// 負債・純資産・収益・評価勘定科目は貸方累積から借方累積を差し引く）。
///
/// # Examples
///
/// ```
/// use periodless_core::{
///     AccountId, Amount, CommittedAt, GeneralLedger, JournalEntry, Ledger,
///     TransactionAt,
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
/// ledger.append(仕訳)?;
///
/// let 総勘定元帳 = GeneralLedger::of(&ledger)?;
/// let 現金のページ = 総勘定元帳.account(&現金);
///
/// assert_eq!(現金のページ.postings().len(), 1);
/// assert_eq!(現金のページ.closing_balance(), 350_000);
/// assert!(ledger.verify().is_ok());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralLedger {
    pages: BTreeMap<AccountId, AccountLedgerPage>,
}

impl GeneralLedger {
    /// 台帳の全レコードから総勘定元帳を生成する。
    ///
    /// 各仕訳レコードの借方明細・貸方明細は、その勘定科目のページへ記帳順
    /// （到達順序）で転記される。明細の正規化順は転記行の並びに影響しない。
    ///
    /// # Errors
    ///
    /// 走査残高または合計の算出が符号付き64bit整数の範囲を超える場合に
    /// [`GeneralLedgerError::BalanceOverflow`] を返す。
    pub fn of(ledger: &Ledger) -> Result<Self, GeneralLedgerError> {
        let mut raw_postings: BTreeMap<AccountId, Vec<RawPosting>> = BTreeMap::new();

        for record in ledger.records() {
            let journal_entry = record.journal_entry();

            for line in journal_entry.debits() {
                raw_postings
                    .entry(line.account_id())
                    .or_default()
                    .push(RawPosting {
                        transaction_at: *journal_entry.transaction_at(),
                        transaction_id: *record.record_hash(),
                        side: LedgerPostingSide::Debit,
                        amount: line.amount(),
                    });
            }

            for line in journal_entry.credits() {
                raw_postings
                    .entry(line.account_id())
                    .or_default()
                    .push(RawPosting {
                        transaction_at: *journal_entry.transaction_at(),
                        transaction_id: *record.record_hash(),
                        side: LedgerPostingSide::Credit,
                        amount: line.amount(),
                    });
            }
        }

        let mut pages = BTreeMap::new();

        for (account_id, raws) in raw_postings {
            let page = finalize_page(account_id, raws)?;
            pages.insert(account_id, page);
        }

        Ok(Self { pages })
    }

    /// 特定の勘定科目のページを抽出する。
    ///
    /// 台帳に一度も転記されていない勘定科目に対しては、転記行が空・借方合計
    /// ゼロ・貸方合計ゼロ・走査残高ゼロの空ページを返す。
    pub fn account(&self, account_id: &AccountId) -> AccountLedgerPage {
        self.pages
            .get(account_id)
            .cloned()
            .unwrap_or_else(|| AccountLedgerPage {
                account_id: *account_id,
                postings: Vec::new(),
                total_debit: Amount::ZERO,
                total_credit: Amount::ZERO,
                closing_balance: 0,
            })
    }

    /// 全ての勘定ページ（勘定科目ID昇順）。
    pub fn accounts(&self) -> impl Iterator<Item = (&AccountId, &AccountLedgerPage)> {
        self.pages.iter()
    }
}

struct RawPosting {
    transaction_at: TransactionAt,
    transaction_id: RecordHash,
    side: LedgerPostingSide,
    amount: Amount,
}

/// 勘定区分（`id >> 60`）が借方性質（資産・費用）であるかどうか。
pub(crate) fn is_debit_nature(account_id: AccountId) -> bool {
    matches!(account_id.as_u64() >> 60, 0b0001 | 0b0100)
}

fn finalize_page(
    account_id: AccountId,
    raws: Vec<RawPosting>,
) -> Result<AccountLedgerPage, GeneralLedgerError> {
    let debit_nature = is_debit_nature(account_id);
    let mut postings = Vec::with_capacity(raws.len());
    let mut total_debit = Amount::ZERO;
    let mut total_credit = Amount::ZERO;
    let mut running_balance: i64 = 0;

    for raw in raws {
        match raw.side {
            LedgerPostingSide::Debit => {
                total_debit = total_debit
                    .checked_add(raw.amount)
                    .map_err(|_| GeneralLedgerError::BalanceOverflow)?;
            }
            LedgerPostingSide::Credit => {
                total_credit = total_credit
                    .checked_add(raw.amount)
                    .map_err(|_| GeneralLedgerError::BalanceOverflow)?;
            }
        }

        let posting_increases_balance =
            matches!(raw.side, LedgerPostingSide::Debit) == debit_nature;

        running_balance = if posting_increases_balance {
            running_balance.checked_add(raw.amount.as_sen())
        } else {
            running_balance.checked_sub(raw.amount.as_sen())
        }
        .ok_or(GeneralLedgerError::BalanceOverflow)?;

        postings.push(LedgerPosting {
            transaction_at: raw.transaction_at,
            transaction_id: raw.transaction_id,
            side: raw.side,
            amount: raw.amount,
            running_balance,
        });
    }

    Ok(AccountLedgerPage {
        account_id,
        postings,
        total_debit,
        total_credit,
        closing_balance: running_balance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CommittedAt;
    use crate::journal_entry::JournalEntry;

    const 現金: u64 = 0x1000_FFFF_0001_0000;
    const 売上: u64 = 0x5000_0000_0001_0000;
    const 雑収入: u64 = 0x5000_0000_0002_0000;
    const 備品: u64 = 0x1000_4000_0017_0000;
    const 買掛金: u64 = 0x2000_EE00_0003_0000;
    const 旅費交通費: u64 = 0x4000_0000_0006_0000;
    const 普通預金: u64 = 0x1000_FE00_0003_0000;

    const 転記列: [(u64, u64, i64); 20] = [
        (旅費交通費, 現金, 500),
        (現金, 売上, 1_000),
        (備品, 買掛金, 2_000),
        (現金, 雑収入, 300),
        (備品, 買掛金, 400),
        (現金, 売上, 700),
        (買掛金, 現金, 900),
        (備品, 買掛金, 600),
        (現金, 売上, 800),
        (買掛金, 現金, 200),
        (備品, 買掛金, 1_100),
        (現金, 雑収入, 250),
        (買掛金, 現金, 350),
        (備品, 買掛金, 450),
        (現金, 売上, 550),
        (買掛金, 現金, 650),
        (備品, 買掛金, 750),
        (現金, 雑収入, 150),
        (買掛金, 現金, 850),
        (現金, 売上, 950),
    ];

    fn 記帳する(
        ledger: &mut Ledger,
        entries: &[(u64, u64, i64)],
        base_minute: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        for (index, (debit, credit, yen)) in entries.iter().enumerate() {
            let 分 = base_minute + index as u32;
            let 日時 = format!("2026-11-13T10:{分:02}:00Z");
            let 仕訳 = JournalEntry::builder()
                .transacted_at(TransactionAt::parse_rfc3339(&日時)?)
                .committed_at(CommittedAt::parse_rfc3339(&日時)?)
                .debit(
                    AccountId::new(*debit).expect("定義済みの勘定科目IDである"),
                    Amount::from_yen(*yen).expect("非負の金額である"),
                )
                .credit(
                    AccountId::new(*credit).expect("定義済みの勘定科目IDである"),
                    Amount::from_yen(*yen).expect("非負の金額である"),
                )
                .build()?;

            ledger.append(仕訳)?;
        }

        Ok(())
    }

    fn 二十件の台帳() -> Ledger {
        let mut ledger = Ledger::new();
        記帳する(&mut ledger, &転記列, 0).expect("二十件の取引を記帳できる");

        ledger
    }

    fn 勘定(id: u64) -> AccountId {
        AccountId::new(id).expect("定義済みの勘定科目IDである")
    }

    #[test]
    fn 借方性質の勘定の走査残高は借方累積から貸方累積を差し引いた値である()
    -> Result<(), Box<dyn std::error::Error>> {
        let 総勘定元帳 = GeneralLedger::of(&二十件の台帳())?;
        let 現金のページ = 総勘定元帳.account(&勘定(現金));

        let 走査残高の列: Vec<i64> = 現金のページ
            .postings()
            .iter()
            .map(|posting| posting.running_balance())
            .collect();

        assert_eq!(
            走査残高の列,
            vec![
                -50_000, 50_000, 80_000, 150_000, 60_000, 140_000, 120_000, 145_000, 110_000,
                165_000, 100_000, 115_000, 30_000, 125_000,
            ]
        );

        Ok(())
    }

    #[test]
    fn 貸方性質の勘定の走査残高は貸方累積から借方累積を差し引いた値である()
    -> Result<(), Box<dyn std::error::Error>> {
        let 総勘定元帳 = GeneralLedger::of(&二十件の台帳())?;
        let 買掛金のページ = 総勘定元帳.account(&勘定(買掛金));

        let 走査残高の列: Vec<i64> = 買掛金のページ
            .postings()
            .iter()
            .map(|posting| posting.running_balance())
            .collect();

        assert_eq!(
            走査残高の列,
            vec![
                200_000, 240_000, 150_000, 210_000, 190_000, 300_000, 265_000, 310_000, 245_000,
                320_000, 235_000,
            ]
        );

        Ok(())
    }

    #[test]
    fn 逆残高は符号付きのまま保持される() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(&mut ledger, &[(旅費交通費, 現金, 500)], 0)?;

        let 総勘定元帳 = GeneralLedger::of(&ledger)?;
        let 現金のページ = 総勘定元帳.account(&勘定(現金));

        assert_eq!(現金のページ.closing_balance(), -50_000);

        Ok(())
    }

    #[test]
    fn 走査残高の算術オーバーフローはエラーを返す() -> Result<(), Box<dyn std::error::Error>> {
        let 巨額 = i64::MAX / 2;
        let entries = [(現金, 売上, 0); 3];

        let mut ledger = Ledger::new();

        for (index, (debit, credit, _)) in entries.iter().enumerate() {
            let 日時 = format!("2026-11-13T11:{index:02}:00Z");
            let 仕訳 = JournalEntry::builder()
                .transacted_at(TransactionAt::parse_rfc3339(&日時)?)
                .committed_at(CommittedAt::parse_rfc3339(&日時)?)
                .debit(勘定(*debit), Amount::new(巨額)?)
                .credit(勘定(*credit), Amount::new(巨額)?)
                .build()?;

            ledger.append(仕訳)?;
        }

        assert_eq!(
            GeneralLedger::of(&ledger),
            Err(GeneralLedgerError::BalanceOverflow)
        );

        Ok(())
    }

    #[test]
    fn 全件の取引が全勘定ページへ正しく転記される() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 二十件の台帳();
        let 総勘定元帳 = GeneralLedger::of(&ledger)?;

        let 転記行の総数: usize = 総勘定元帳
            .accounts()
            .map(|(_, page)| page.postings().len())
            .sum();

        assert_eq!(転記行の総数, 40);
        assert_eq!(総勘定元帳.accounts().count(), 6);

        let 現金のページ = 総勘定元帳.account(&勘定(現金));
        assert_eq!(現金のページ.postings().len(), 14);
        assert_eq!(現金のページ.total_debit().as_sen(), 470_000);
        assert_eq!(現金のページ.total_credit().as_sen(), 345_000);

        Ok(())
    }

    #[test]
    fn 全ページの借方転記合計と貸方転記合計は一致する() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 二十件の台帳();
        let 総勘定元帳 = GeneralLedger::of(&ledger)?;

        let 全借方合計: i64 = 総勘定元帳
            .accounts()
            .map(|(_, page)| page.total_debit().as_sen())
            .sum();
        let 全貸方合計: i64 = 総勘定元帳
            .accounts()
            .map(|(_, page)| page.total_credit().as_sen())
            .sum();
        let 全取引の合計: i64 = 転記列.iter().map(|(_, _, yen)| yen).sum::<i64>() * 100;

        assert_eq!(全借方合計, 全取引の合計);
        assert_eq!(全貸方合計, 全取引の合計);

        Ok(())
    }

    #[test]
    fn 各ページの最終走査残高は手計算と一致する() -> Result<(), Box<dyn std::error::Error>> {
        let 総勘定元帳 = GeneralLedger::of(&二十件の台帳())?;

        let 手計算 = [
            (現金, 125_000),
            (旅費交通費, 50_000),
            (備品, 530_000),
            (買掛金, 235_000),
            (売上, 400_000),
            (雑収入, 70_000),
        ];

        for (account, expected) in 手計算 {
            let page = 総勘定元帳.account(&勘定(account));

            assert_eq!(page.closing_balance(), expected, "勘定 {account:#018x}");
        }

        Ok(())
    }

    #[test]
    fn 転記行の取引IDで元の仕訳レコードを特定できる() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 二十件の台帳();
        let 総勘定元帳 = GeneralLedger::of(&ledger)?;
        let 現金のページ = 総勘定元帳.account(&勘定(現金));

        let 最初の転記行 = 現金のページ
            .postings()
            .first()
            .expect("現金への転記が存在する");

        let 元のレコード = ledger
            .records()
            .iter()
            .find(|record| record.record_hash() == &最初の転記行.transaction_id())
            .expect("取引IDで元の仕訳レコードを特定できる");

        let 元の仕訳が現金を含む = 元のレコード
            .journal_entry()
            .debits()
            .iter()
            .chain(元のレコード.journal_entry().credits())
            .any(|line| line.account_id() == 勘定(現金));

        assert!(元の仕訳が現金を含む);

        Ok(())
    }

    #[test]
    fn 生成の決定性() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 二十件の台帳();

        let 一回目 = GeneralLedger::of(&ledger)?;
        let 二回目 = GeneralLedger::of(&ledger)?;

        assert_eq!(一回目, 二回目);

        Ok(())
    }

    #[test]
    fn 取得操作は台帳を変更しない() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 二十件の台帳();
        let 記帳前の件数 = ledger.records().len();

        let 総勘定元帳 = GeneralLedger::of(&ledger)?;

        assert_eq!(ledger.records().len(), 記帳前の件数);
        assert_eq!(総勘定元帳.accounts().count(), 6);
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 要求した勘定のみのページが抽出される() -> Result<(), Box<dyn std::error::Error>> {
        let ledger = 二十件の台帳();
        let 総勘定元帳 = GeneralLedger::of(&ledger)?;
        let 買掛金のページ = 総勘定元帳.account(&勘定(買掛金));

        assert_eq!(買掛金のページ.postings().len(), 11);
        assert_eq!(買掛金のページ.total_debit().as_sen(), 295_000);
        assert_eq!(買掛金のページ.total_credit().as_sen(), 530_000);

        for posting in 買掛金のページ.postings() {
            let 元のレコード = ledger
                .records()
                .iter()
                .find(|record| record.record_hash() == &posting.transaction_id())
                .expect("転記行の取引IDで元のレコードを特定できる");

            let 元の仕訳が買掛金を含む = 元のレコード
                .journal_entry()
                .debits()
                .iter()
                .chain(元のレコード.journal_entry().credits())
                .any(|line| line.account_id() == 勘定(買掛金));

            assert!(元の仕訳が買掛金を含む);
        }

        Ok(())
    }

    #[test]
    fn 未転記の勘定科目は空ページとして生成される() -> Result<(), Box<dyn std::error::Error>> {
        let 総勘定元帳 = GeneralLedger::of(&二十件の台帳())?;
        let 普通預金のページ = 総勘定元帳.account(&勘定(普通預金));

        assert!(普通預金のページ.postings().is_empty());
        assert_eq!(普通預金のページ.total_debit(), Amount::ZERO);
        assert_eq!(普通預金のページ.total_credit(), Amount::ZERO);
        assert_eq!(普通預金のページ.closing_balance(), 0);

        Ok(())
    }

    #[test]
    fn 追記前に生成した総勘定元帳は追記後も十件分のままである()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(&mut ledger, &転記列[..10], 0)?;

        let 追記前の元帳 = GeneralLedger::of(&ledger)?;
        let 追記前の現金 = 追記前の元帳.account(&勘定(現金));

        assert_eq!(追記前の現金.postings().len(), 7);
        assert_eq!(追記前の現金.closing_balance(), 120_000);
        assert!(ledger.verify().is_ok());

        記帳する(&mut ledger, &転記列[10..], 10)?;

        assert_eq!(追記前の現金.postings().len(), 7);
        assert_eq!(追記前の現金.closing_balance(), 120_000);
        assert!(ledger.verify().is_ok());

        Ok(())
    }

    #[test]
    fn 追記後の再生成には二十件分の転記が反映される() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(&mut ledger, &転記列[..10], 0)?;

        let 追記前の元帳 = GeneralLedger::of(&ledger)?;
        記帳する(&mut ledger, &転記列[10..], 10)?;
        let 追記後の元帳 = GeneralLedger::of(&ledger)?;

        let 追記後の現金 = 追記後の元帳.account(&勘定(現金));
        let 追記前の現金 = 追記前の元帳.account(&勘定(現金));

        assert_eq!(追記後の現金.postings().len(), 14);
        assert_eq!(追記後の現金.closing_balance(), 125_000);
        assert_eq!(追記後の元帳.accounts().count(), 6);
        assert_ne!(追記後の現金.postings(), 追記前の現金.postings());

        Ok(())
    }

    #[test]
    fn いずれの時点でも台帳の検証は成功する() -> Result<(), Box<dyn std::error::Error>> {
        let mut ledger = Ledger::new();
        記帳する(&mut ledger, &転記列[..10], 0)?;

        let 追記前の元帳 = GeneralLedger::of(&ledger)?;
        assert!(ledger.verify().is_ok());
        assert!(追記前の元帳.accounts().count() > 0);

        記帳する(&mut ledger, &転記列[10..], 10)?;

        let 追記後の元帳 = GeneralLedger::of(&ledger)?;
        assert!(ledger.verify().is_ok());
        assert!(追記後の元帳.accounts().count() > 0);

        Ok(())
    }
}
