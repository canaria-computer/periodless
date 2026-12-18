use crate::account_id::AccountId;
use crate::amount::Amount;
use crate::calendar_date::CalendarDate;
use crate::journal_entry::JournalLine;
use crate::rate::Rate;
use crate::record_hash::RecordHash;
use crate::validation::ValidationError;
use core::fmt::{Display, Formatter, Result as FormatResult};

pub(crate) const BUILDINGS: u64 = 0x1000_4000_0017_0000;
pub(crate) const EQUIPMENT: u64 = 0x1000_3F00_0018_0000;
pub(crate) const VEHICLES: u64 = 0x1000_3E00_0019_0000;
pub(crate) const ACCUMULATED_DEPRECIATION: u64 = 0x6000_0000_0002_0000;
pub(crate) const DEPRECIATION_EXPENSES: u64 = 0x4000_0000_000F_0000;
pub(crate) const PREPAID_EXPENSES: u64 = 0x1000_9F00_000C_0000;
pub(crate) const UNEARNED_REVENUES: u64 = 0x2000_A900_000E_0000;
pub(crate) const ACCRUED_EXPENSES: u64 = 0x2000_AF00_0008_0000;
pub(crate) const ACCRUED_REVENUES: u64 = 0x1000_9E00_000D_0000;
pub(crate) const RENT_EXPENSES: u64 = 0x4000_0000_000A_0000;
pub(crate) const INSURANCE_EXPENSES: u64 = 0x4000_0000_000B_0000;
pub(crate) const INTEREST_EXPENSES: u64 = 0x4000_0000_0012_0000;
pub(crate) const SALARIES_EXPENSES: u64 = 0x4000_0000_0004_0000;
pub(crate) const RENT_INCOME: u64 = 0x5000_0000_0004_0000;
pub(crate) const INTEREST_INCOME: u64 = 0x5000_0000_0003_0000;

const EXPENSE_CATEGORY: u64 = 0b0100;
const REVENUE_CATEGORY: u64 = 0b0101;

/// 附随情報。仕訳に付与する構造化された付帯情報。
///
/// 決算整理の算定の基になる2種の基準（固定資産の償却の基準・経過勘定項目の
/// 認識の基準）、既存の基準への記帳を示す参照、自動算定した決算整理仕訳の
/// 根拠からなる。付与した順に保持され、列内の位置は基準への記帳の参照の
/// 識別子になる。附随情報は仕訳の構成要素であり、等価性・ハッシュ・
/// レコードハッシュに反映される。
///
/// # Examples
///
/// 仕訳に基準を付与して台帳へ追記し、後からその基準への記帳を参照する:
///
/// ```
/// use periodless_core::{
///     AccrualBasis, AccountId, Amount, BasisPosting, BasisReference, CalendarDate, CommittedAt,
///     FixedAssetBasis, JournalEntry, Ledger, PeriodLength, RecognitionSchedule, Supplement,
///     TransactionAt,
/// };
///
/// let 現金 = AccountId::new(0x1000_FFFF_0001_0000)?;
/// let 備品 = AccountId::new(0x1000_3F00_0018_0000)?;
/// let 未払金 = AccountId::new(0x2000_B000_0007_0000)?;
/// let 支払保険料 = AccountId::new(0x4000_0000_000B_0000)?;
/// let 前払費用 = AccountId::new(0x1000_9F00_000C_0000)?;
///
/// let 支払 = JournalEntry::builder()
///     .transacted_at(TransactionAt::parse_rfc3339("2026-07-10T02:19:00Z")?)
///     .committed_at(CommittedAt::parse_rfc3339("2026-07-10T02:20:00Z")?)
///     .debit(備品, Amount::from_yen(1_000_000)?)
///     .debit(支払保険料, Amount::from_yen(120_000)?)
///     .credit(未払金, Amount::from_yen(1_000_000)?)
///     .credit(現金, Amount::from_yen(120_000)?)
///     .supplement(Supplement::FixedAssetBasis(FixedAssetBasis::new(
///         備品,
///         CalendarDate::new(2026, 7, 10)?,
///         60,
///     )))
///     .supplement(Supplement::AccrualBasis(AccrualBasis::new(
///         前払費用,
///         支払保険料,
///         RecognitionSchedule::EvenlyOverPeriod {
///             amount: Amount::from_yen(120_000)?,
///             start_on: CalendarDate::new(2026, 7, 10)?,
///             length: PeriodLength::Months(12),
///         },
///     )))
///     .build()?;
///
/// assert_eq!(支払.journal_entry().supplements().len(), 2);
///
/// let mut ledger = Ledger::new();
/// let record = ledger.append(支払)?;
///
/// let 整理 = JournalEntry::builder()
///     .transacted_at(TransactionAt::parse_rfc3339("2026-12-31T15:00:00Z")?)
///     .committed_at(CommittedAt::parse_rfc3339("2027-01-05T02:20:00Z")?)
///     .debit(前払費用, Amount::from_yen(60_000)?)
///     .credit(支払保険料, Amount::from_yen(60_000)?)
///     .supplement(Supplement::BasisPosting(BasisPosting::new(
///         BasisReference::new(*record.record_hash(), 1),
///     )))
///     .build()?;
///
/// assert_eq!(
///     整理.journal_entry().supplements(),
///     &[Supplement::BasisPosting(BasisPosting::new(BasisReference::new(
///         *record.record_hash(),
///         1
///     )))]
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Supplement {
    /// 固定資産の償却の基準。
    FixedAssetBasis(FixedAssetBasis),
    /// 経過勘定項目の認識の基準。
    AccrualBasis(AccrualBasis),
    /// 基準への記帳の参照。
    BasisPosting(BasisPosting),
    /// 決算整理の根拠。
    ClosingAdjustmentBasis(ClosingAdjustmentBasis),
}

/// 決算整理の根拠。自動算定した決算整理仕訳に付与し、整理の種類と期末日を
/// 保持する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClosingAdjustmentBasis {
    kind: ClosingAdjustmentKind,
    closing_on: CalendarDate,
}

impl ClosingAdjustmentBasis {
    /// 整理の種類と期末日から決算整理の根拠を作る。
    pub fn new(kind: ClosingAdjustmentKind, closing_on: CalendarDate) -> Self {
        Self { kind, closing_on }
    }

    /// 整理の種類。
    pub fn kind(&self) -> ClosingAdjustmentKind {
        self.kind
    }

    /// 期末日。
    pub fn closing_on(&self) -> CalendarDate {
        self.closing_on
    }
}

/// 決算整理の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClosingAdjustmentKind {
    /// 当座借越の振替。
    BankOverdraftTransfer,
    /// 期首商品棚卸高の振替。
    OpeningMerchandiseTransfer,
    /// 期末商品棚卸高の記入。
    ClosingMerchandiseInventory,
    /// 貸倒見積。
    DoubtfulAccountsEstimate,
    /// 減価償却。
    Depreciation,
    /// 貯蔵品棚卸。
    SuppliesInventory,
    /// 経過勘定の整理。
    AccrualAdjustment,
    /// 現金過不足の整理。
    CashOverAndShortDisposal,
    /// 法人税等の計上。
    IncomeTaxesAccrual,
    /// 仮払法人税等の切崩し。
    PrepaidIncomeTaxesConsumption,
    /// 消費税の確定。
    ConsumptionTaxDetermination,
}

impl ClosingAdjustmentKind {
    /// レコードハッシュの preimage に書き出す種類のタグ。
    fn tag(self) -> u32 {
        match self {
            ClosingAdjustmentKind::BankOverdraftTransfer => 1,
            ClosingAdjustmentKind::OpeningMerchandiseTransfer => 2,
            ClosingAdjustmentKind::ClosingMerchandiseInventory => 3,
            ClosingAdjustmentKind::DoubtfulAccountsEstimate => 4,
            ClosingAdjustmentKind::Depreciation => 5,
            ClosingAdjustmentKind::SuppliesInventory => 6,
            ClosingAdjustmentKind::AccrualAdjustment => 7,
            ClosingAdjustmentKind::CashOverAndShortDisposal => 8,
            ClosingAdjustmentKind::IncomeTaxesAccrual => 9,
            ClosingAdjustmentKind::PrepaidIncomeTaxesConsumption => 10,
            ClosingAdjustmentKind::ConsumptionTaxDetermination => 11,
        }
    }
}

impl Display for ClosingAdjustmentKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        let name = match self {
            ClosingAdjustmentKind::BankOverdraftTransfer => "当座借越の振替",
            ClosingAdjustmentKind::OpeningMerchandiseTransfer => "期首商品棚卸高の振替",
            ClosingAdjustmentKind::ClosingMerchandiseInventory => "期末商品棚卸高の記入",
            ClosingAdjustmentKind::DoubtfulAccountsEstimate => "貸倒見積",
            ClosingAdjustmentKind::Depreciation => "減価償却",
            ClosingAdjustmentKind::SuppliesInventory => "貯蔵品棚卸",
            ClosingAdjustmentKind::AccrualAdjustment => "経過勘定の整理",
            ClosingAdjustmentKind::CashOverAndShortDisposal => "現金過不足の整理",
            ClosingAdjustmentKind::IncomeTaxesAccrual => "法人税等の計上",
            ClosingAdjustmentKind::PrepaidIncomeTaxesConsumption => "仮払法人税等の切崩し",
            ClosingAdjustmentKind::ConsumptionTaxDetermination => "消費税の確定",
        };

        formatter.write_str(name)
    }
}

/// 固定資産の償却の基準。
///
/// 資産の勘定科目・償却の起算日・起算日からの耐用月数・残存価額・起算日の時点
/// で償却済みの額を保持する。期首残高で持ち込んだ資産は、残りの耐用月数と
/// 償却済みの額で表す。残存価額と償却済みの額は、指定しなければゼロである。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FixedAssetBasis {
    asset: AccountId,
    start_on: CalendarDate,
    useful_life_months: u32,
    residual_value: Amount,
    already_depreciated: Amount,
}

impl FixedAssetBasis {
    /// 資産の勘定科目・償却の起算日・耐用月数から償却の基準を作る。
    /// 残存価額と償却済みの額はゼロとする。
    pub fn new(asset: AccountId, start_on: CalendarDate, useful_life_months: u32) -> Self {
        Self {
            asset,
            start_on,
            useful_life_months,
            residual_value: Amount::ZERO,
            already_depreciated: Amount::ZERO,
        }
    }

    /// 残存価額を指定した償却の基準を返す。
    pub fn with_residual_value(self, residual_value: Amount) -> Self {
        Self {
            residual_value,
            ..self
        }
    }

    /// 起算日の時点で償却済みの額を指定した償却の基準を返す。
    pub fn with_already_depreciated(self, already_depreciated: Amount) -> Self {
        Self {
            already_depreciated,
            ..self
        }
    }

    /// 資産の勘定科目（建物・備品・車両運搬具のいずれか）。
    pub fn asset(&self) -> AccountId {
        self.asset
    }

    /// 償却の起算日。
    pub fn start_on(&self) -> CalendarDate {
        self.start_on
    }

    /// 起算日からの耐用月数。
    pub fn useful_life_months(&self) -> u32 {
        self.useful_life_months
    }

    /// 残存価額。
    pub fn residual_value(&self) -> Amount {
        self.residual_value
    }

    /// 起算日の時点で償却済みの額。
    pub fn already_depreciated(&self) -> Amount {
        self.already_depreciated
    }
}

/// 経過勘定項目の認識の基準。
///
/// 経過勘定科目（前払費用・前受収益・未払費用・未収収益）と、対応する費用・
/// 収益の勘定科目、認識の算定方法を保持する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AccrualBasis {
    accrual_account: AccountId,
    counterpart_account: AccountId,
    schedule: RecognitionSchedule,
}

impl AccrualBasis {
    /// 経過勘定科目・対応する費用・収益の勘定科目・認識の算定方法から認識の
    /// 基準を作る。
    pub fn new(
        accrual_account: AccountId,
        counterpart_account: AccountId,
        schedule: RecognitionSchedule,
    ) -> Self {
        Self {
            accrual_account,
            counterpart_account,
            schedule,
        }
    }

    /// 経過勘定科目。
    pub fn accrual_account(&self) -> AccountId {
        self.accrual_account
    }

    /// 対応する費用・収益の勘定科目。
    pub fn counterpart_account(&self) -> AccountId {
        self.counterpart_account
    }

    /// 認識の算定方法。
    pub fn schedule(&self) -> RecognitionSchedule {
        self.schedule
    }
}

/// 認識の算定方法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecognitionSchedule {
    /// 期間均等。起算日から指定した期間にわたって、金額を均等に認識する。
    EvenlyOverPeriod {
        /// 期間にわたって認識する金額。
        amount: Amount,
        /// 起算日。
        start_on: CalendarDate,
        /// 起算日からの期間。
        length: PeriodLength,
    },
    /// 利息。起算日から、元本に年利率を掛けた額を経過に応じて認識する。
    Interest {
        /// 元本。
        principal: Amount,
        /// 年利率。
        annual_rate: Rate,
        /// 起算日。
        start_on: CalendarDate,
        /// 経過の計算の単位。
        convention: AccrualConvention,
    },
    /// 固定。認識額は変化せず、金額は支払などによって精算される。
    Fixed {
        /// 精算待ちの金額。
        amount: Amount,
    },
}

/// 期間均等の期間。起算日からの月数または日数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeriodLength {
    /// 起算日からの月数。
    Months(u32),
    /// 起算日からの日数。
    Days(u32),
}

/// 利息の経過の計算の単位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccrualConvention {
    /// 暦月で数える。
    ByMonths,
    /// 日数で数える。
    ByDays,
}

/// 基準への記帳の参照。付与した仕訳が、既存の基準に対する記帳であることを
/// 示す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BasisPosting {
    basis: BasisReference,
}

impl BasisPosting {
    /// 参照先の基準から基準への記帳の参照を作る。
    pub fn new(basis: BasisReference) -> Self {
        Self { basis }
    }

    /// 参照先の基準。
    pub fn basis(&self) -> BasisReference {
        self.basis
    }
}

/// 基準の参照。基準が付与されている仕訳レコードのレコードハッシュと、その
/// 仕訳の附随情報の列内の位置で基準を特定する。仕訳は不変なので、作った後に
/// 参照先が変わることはない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BasisReference {
    record_hash: RecordHash,
    position: u32,
}

impl BasisReference {
    /// 基準が付与されている仕訳レコードのレコードハッシュと、その附随情報の
    /// 列内の位置（付与順、先頭を0とする）から基準の参照を作る。
    pub fn new(record_hash: RecordHash, position: u32) -> Self {
        Self {
            record_hash,
            position,
        }
    }

    /// 基準が付与されている仕訳レコードのレコードハッシュ。
    pub fn record_hash(&self) -> RecordHash {
        self.record_hash
    }

    /// 附随情報の列内の位置（付与順、先頭を0とする）。
    pub fn position(&self) -> u32 {
        self.position
    }
}

impl Supplement {
    /// 基準に対応する損益勘定。固定資産の償却の基準では減価償却費、経過勘定項目の
    /// 認識の基準では対応する費用・収益の勘定科目。基準への記帳の参照と決算整理の
    /// 根拠にはない。
    pub(crate) fn profit_and_loss_account(&self) -> Option<AccountId> {
        match self {
            Supplement::FixedAssetBasis(_) => AccountId::new(DEPRECIATION_EXPENSES).ok(),
            Supplement::AccrualBasis(basis) => Some(basis.counterpart_account()),
            Supplement::BasisPosting(_) | Supplement::ClosingAdjustmentBasis(_) => None,
        }
    }

    /// レコードハッシュの preimage
    /// に「種別タグ u32 BE || 種別ごとの欄」として書き出す。
    pub(crate) fn extend_preimage(&self, bytes: &mut Vec<u8>) {
        match self {
            Supplement::FixedAssetBasis(basis) => {
                bytes.extend_from_slice(&FIXED_ASSET_BASIS_TAG.to_be_bytes());
                bytes.extend_from_slice(&basis.asset.as_u64().to_be_bytes());
                basis.start_on.extend_preimage(bytes);
                bytes.extend_from_slice(&basis.useful_life_months.to_be_bytes());
                bytes.extend_from_slice(&basis.residual_value.as_sen().to_be_bytes());
                bytes.extend_from_slice(&basis.already_depreciated.as_sen().to_be_bytes());
            }
            Supplement::AccrualBasis(basis) => {
                bytes.extend_from_slice(&ACCRUAL_BASIS_TAG.to_be_bytes());
                bytes.extend_from_slice(&basis.accrual_account.as_u64().to_be_bytes());
                bytes.extend_from_slice(&basis.counterpart_account.as_u64().to_be_bytes());
                basis.schedule.extend_preimage(bytes);
            }
            Supplement::BasisPosting(posting) => {
                bytes.extend_from_slice(&BASIS_POSTING_TAG.to_be_bytes());
                bytes.extend_from_slice(posting.basis.record_hash.as_bytes());
                bytes.extend_from_slice(&posting.basis.position.to_be_bytes());
            }
            Supplement::ClosingAdjustmentBasis(basis) => {
                bytes.extend_from_slice(&CLOSING_ADJUSTMENT_BASIS_TAG.to_be_bytes());
                bytes.extend_from_slice(&basis.kind.tag().to_be_bytes());
                basis.closing_on.extend_preimage(bytes);
            }
        }
    }
}

impl RecognitionSchedule {
    /// レコードハッシュの preimage
    /// に「算定方法のタグ u32 BE || 算定方法ごとの欄」として書き出す。
    pub(crate) fn extend_preimage(&self, bytes: &mut Vec<u8>) {
        match self {
            RecognitionSchedule::EvenlyOverPeriod {
                amount,
                start_on,
                length,
            } => {
                bytes.extend_from_slice(&EVENLY_OVER_PERIOD_TAG.to_be_bytes());
                bytes.extend_from_slice(&amount.as_sen().to_be_bytes());
                start_on.extend_preimage(bytes);
                bytes.extend_from_slice(&length.tag().to_be_bytes());
                bytes.extend_from_slice(&length.months_or_days().to_be_bytes());
            }
            RecognitionSchedule::Interest {
                principal,
                annual_rate,
                start_on,
                convention,
            } => {
                bytes.extend_from_slice(&INTEREST_TAG.to_be_bytes());
                bytes.extend_from_slice(&principal.as_sen().to_be_bytes());
                annual_rate.extend_preimage(bytes);
                start_on.extend_preimage(bytes);
                bytes.extend_from_slice(&convention.tag().to_be_bytes());
            }
            RecognitionSchedule::Fixed { amount } => {
                bytes.extend_from_slice(&FIXED_TAG.to_be_bytes());
                bytes.extend_from_slice(&amount.as_sen().to_be_bytes());
            }
        }
    }
}

impl PeriodLength {
    fn tag(self) -> u32 {
        match self {
            PeriodLength::Months(_) => MONTHS_TAG,
            PeriodLength::Days(_) => DAYS_TAG,
        }
    }

    fn months_or_days(self) -> u32 {
        match self {
            PeriodLength::Months(count) | PeriodLength::Days(count) => count,
        }
    }
}

impl AccrualConvention {
    fn tag(self) -> u32 {
        match self {
            AccrualConvention::ByMonths => BY_MONTHS_TAG,
            AccrualConvention::ByDays => BY_DAYS_TAG,
        }
    }
}

const FIXED_ASSET_BASIS_TAG: u32 = 1;
const ACCRUAL_BASIS_TAG: u32 = 2;
const BASIS_POSTING_TAG: u32 = 3;
const CLOSING_ADJUSTMENT_BASIS_TAG: u32 = 4;
const EVENLY_OVER_PERIOD_TAG: u32 = 1;
const INTEREST_TAG: u32 = 2;
const FIXED_TAG: u32 = 3;
const MONTHS_TAG: u32 = 1;
const DAYS_TAG: u32 = 2;
const BY_MONTHS_TAG: u32 = 1;
const BY_DAYS_TAG: u32 = 2;

/// 附随情報の検証で検出された違反の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupplementViolation {
    /// 資産の勘定科目が、建物・備品・車両運搬具のいずれでもない（償却対象外）。
    NonDepreciableAsset { account_id: AccountId },
    /// 耐用月数が1未満である。
    InvalidUsefulLifeMonths { useful_life_months: u32 },
    /// 基準を付与した仕訳に、資産の勘定科目の借方明細がない。
    AssetDebitLineMissing { account_id: AccountId },
    /// 残存価額と償却済みの額の合計が、取得原価を超える。
    ResidualAndDepreciatedExceedCost { account_id: AccountId },
    /// 償却済みの額の合計が、減価償却累計額の貸方明細と一致しない。
    AccumulatedDepreciationMismatch {
        total_already_depreciated: Amount,
        accumulated_depreciation_credit: Option<Amount>,
    },
    /// 経過勘定科目が、前払費用・前受収益・未払費用・未収収益のいずれでもない。
    NonAccrualAccount { account_id: AccountId },
    /// 対応する勘定科目が、経過勘定になりうる費用・収益の標準科目でない。
    NonAccrualCounterpart { account_id: AccountId },
    /// 経過勘定科目と対応する勘定科目の勘定区分が対応しない。
    CounterpartCategoryMismatch {
        accrual_account_id: AccountId,
        counterpart_account_id: AccountId,
    },
    /// 認識の算定方法の金額または元本が0である。
    ZeroAmount { amount: Amount },
    /// 期間均等の月数または日数が1未満である。
    InvalidPeriodLength { length: u32 },
    /// 利息の年利率が0である。
    ZeroRate { rate: Rate },
}

impl Display for SupplementViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FormatResult {
        match self {
            SupplementViolation::NonDepreciableAsset { account_id } => write!(
                formatter,
                "勘定科目 {:#018x} は償却対象の資産ではありません",
                account_id.as_u64()
            ),
            SupplementViolation::InvalidUsefulLifeMonths { useful_life_months } => write!(
                formatter,
                "耐用月数 {useful_life_months} は1以上でなければなりません"
            ),
            SupplementViolation::AssetDebitLineMissing { account_id } => write!(
                formatter,
                "資産の勘定科目 {:#018x} の借方明細がありません",
                account_id.as_u64()
            ),
            SupplementViolation::ResidualAndDepreciatedExceedCost { account_id } => write!(
                formatter,
                "残存価額と償却済みの額の合計が取得原価を超えています（勘定科目 {:#018x}）",
                account_id.as_u64()
            ),
            SupplementViolation::AccumulatedDepreciationMismatch {
                total_already_depreciated,
                accumulated_depreciation_credit,
            } => match accumulated_depreciation_credit {
                Some(credit) => write!(
                    formatter,
                    "償却済みの額の合計 {total_already_depreciated} 円が減価償却累計額の貸方明細 {credit} 円と一致しません"
                ),
                None => write!(
                    formatter,
                    "減価償却累計額の貸方明細がないのに償却済みの額 {total_already_depreciated} 円があります"
                ),
            },
            SupplementViolation::NonAccrualAccount { account_id } => write!(
                formatter,
                "勘定科目 {:#018x} は経過勘定科目ではありません",
                account_id.as_u64()
            ),
            SupplementViolation::NonAccrualCounterpart { account_id } => write!(
                formatter,
                "勘定科目 {:#018x} は経過勘定になりうる費用・収益の標準科目ではありません",
                account_id.as_u64()
            ),
            SupplementViolation::CounterpartCategoryMismatch {
                accrual_account_id,
                counterpart_account_id,
            } => write!(
                formatter,
                "経過勘定科目 {:#018x} に勘定科目 {:#018x} を対応させることはできません",
                accrual_account_id.as_u64(),
                counterpart_account_id.as_u64()
            ),
            SupplementViolation::ZeroAmount { amount } => {
                write!(formatter, "金額 {amount} 円は0より大きくなければなりません")
            }
            SupplementViolation::InvalidPeriodLength { length } => {
                write!(
                    formatter,
                    "期間の月数または日数 {length} は1以上でなければなりません"
                )
            }
            SupplementViolation::ZeroRate { rate } => {
                write!(formatter, "年利率 {rate} は0より大きくなければなりません")
            }
        }
    }
}

impl core::error::Error for SupplementViolation {}

/// 仕訳に付与された附随情報を検証し、検出した違反をすべて `errors` に加える。
///
/// 基準の内容と、同じ仕訳の借方明細列・貸方明細列との整合を検証する。基準
/// への記帳の参照は構築時には判定せず、参照先の妥当性は台帳への追記時に
/// 判定する。
pub(crate) fn collect_supplement_violations(
    supplements: &[Supplement],
    debits: &[JournalLine],
    credits: &[JournalLine],
    errors: &mut Vec<ValidationError>,
) {
    let accumulated_depreciation_credit = single_line_amount(credits, ACCUMULATED_DEPRECIATION);
    let mut total_already_depreciated = Some(Amount::ZERO);
    let mut first_fixed_asset_position = None;

    for (position, supplement) in supplements.iter().enumerate() {
        match supplement {
            Supplement::FixedAssetBasis(basis) => {
                collect_fixed_asset_violations(basis, debits, position, errors);

                if accumulated_depreciation_credit.is_none()
                    && basis.already_depreciated() != Amount::ZERO
                {
                    errors.push(ValidationError::Supplement {
                        position,
                        violation: SupplementViolation::AccumulatedDepreciationMismatch {
                            total_already_depreciated: basis.already_depreciated(),
                            accumulated_depreciation_credit: None,
                        },
                    });
                }

                total_already_depreciated = total_already_depreciated
                    .and_then(|total| total.checked_add(basis.already_depreciated()).ok());
                first_fixed_asset_position.get_or_insert(position);
            }
            Supplement::AccrualBasis(basis) => {
                collect_accrual_violations(basis, position, errors);
            }
            Supplement::BasisPosting(_) | Supplement::ClosingAdjustmentBasis(_) => {}
        }
    }

    if let (Some(accumulated_depreciation_credit), Some(total_already_depreciated), Some(position)) = (
        accumulated_depreciation_credit,
        total_already_depreciated,
        first_fixed_asset_position,
    ) && total_already_depreciated != accumulated_depreciation_credit
    {
        errors.push(ValidationError::Supplement {
            position,
            violation: SupplementViolation::AccumulatedDepreciationMismatch {
                total_already_depreciated,
                accumulated_depreciation_credit: Some(accumulated_depreciation_credit),
            },
        });
    }
}

fn collect_fixed_asset_violations(
    basis: &FixedAssetBasis,
    debits: &[JournalLine],
    position: usize,
    errors: &mut Vec<ValidationError>,
) {
    let asset = basis.asset();

    if !is_depreciable_asset(asset) {
        errors.push(ValidationError::Supplement {
            position,
            violation: SupplementViolation::NonDepreciableAsset { account_id: asset },
        });
    }

    if basis.useful_life_months() == 0 {
        errors.push(ValidationError::Supplement {
            position,
            violation: SupplementViolation::InvalidUsefulLifeMonths {
                useful_life_months: basis.useful_life_months(),
            },
        });
    }

    let Some(cost) = single_line_amount(debits, asset.as_u64()) else {
        errors.push(ValidationError::Supplement {
            position,
            violation: SupplementViolation::AssetDebitLineMissing { account_id: asset },
        });
        return;
    };

    let within_cost = basis
        .residual_value()
        .checked_add(basis.already_depreciated())
        .is_ok_and(|total| total <= cost);

    if !within_cost {
        errors.push(ValidationError::Supplement {
            position,
            violation: SupplementViolation::ResidualAndDepreciatedExceedCost { account_id: asset },
        });
    }
}

fn is_depreciable_asset(account_id: AccountId) -> bool {
    matches!(account_id.as_u64(), BUILDINGS | EQUIPMENT | VEHICLES)
}

fn collect_accrual_violations(
    basis: &AccrualBasis,
    position: usize,
    errors: &mut Vec<ValidationError>,
) {
    let accrual_account = basis.accrual_account();
    let counterpart_account = basis.counterpart_account();
    let accrual_expects_expense = accrual_account_expects_expense(accrual_account);

    if accrual_expects_expense.is_none() {
        errors.push(ValidationError::Supplement {
            position,
            violation: SupplementViolation::NonAccrualAccount {
                account_id: accrual_account,
            },
        });
    }

    let is_standard_counterpart = is_accrual_counterpart(counterpart_account);

    if !is_standard_counterpart {
        errors.push(ValidationError::Supplement {
            position,
            violation: SupplementViolation::NonAccrualCounterpart {
                account_id: counterpart_account,
            },
        });
    }

    if let Some(expects_expense) = accrual_expects_expense
        && is_standard_counterpart
    {
        let expected_category = if expects_expense {
            EXPENSE_CATEGORY
        } else {
            REVENUE_CATEGORY
        };

        if counterpart_account.as_u64() >> 60 != expected_category {
            errors.push(ValidationError::Supplement {
                position,
                violation: SupplementViolation::CounterpartCategoryMismatch {
                    accrual_account_id: accrual_account,
                    counterpart_account_id: counterpart_account,
                },
            });
        }
    }

    collect_schedule_violations(basis.schedule(), position, errors);
}

pub(crate) fn accrual_account_expects_expense(account_id: AccountId) -> Option<bool> {
    match account_id.as_u64() {
        PREPAID_EXPENSES | ACCRUED_EXPENSES => Some(true),
        UNEARNED_REVENUES | ACCRUED_REVENUES => Some(false),
        _ => None,
    }
}

fn is_accrual_counterpart(account_id: AccountId) -> bool {
    matches!(
        account_id.as_u64(),
        RENT_EXPENSES
            | INSURANCE_EXPENSES
            | INTEREST_EXPENSES
            | SALARIES_EXPENSES
            | RENT_INCOME
            | INTEREST_INCOME
    )
}

fn collect_schedule_violations(
    schedule: RecognitionSchedule,
    position: usize,
    errors: &mut Vec<ValidationError>,
) {
    match schedule {
        RecognitionSchedule::EvenlyOverPeriod { amount, length, .. } => {
            if amount == Amount::ZERO {
                errors.push(ValidationError::Supplement {
                    position,
                    violation: SupplementViolation::ZeroAmount { amount },
                });
            }

            if let PeriodLength::Months(0) | PeriodLength::Days(0) = length {
                errors.push(ValidationError::Supplement {
                    position,
                    violation: SupplementViolation::InvalidPeriodLength { length: 0 },
                });
            }
        }
        RecognitionSchedule::Interest {
            principal,
            annual_rate,
            ..
        } => {
            if principal == Amount::ZERO {
                errors.push(ValidationError::Supplement {
                    position,
                    violation: SupplementViolation::ZeroAmount { amount: principal },
                });
            }

            if annual_rate.is_zero() {
                errors.push(ValidationError::Supplement {
                    position,
                    violation: SupplementViolation::ZeroRate { rate: annual_rate },
                });
            }
        }
        RecognitionSchedule::Fixed { amount } => {
            if amount == Amount::ZERO {
                errors.push(ValidationError::Supplement {
                    position,
                    violation: SupplementViolation::ZeroAmount { amount },
                });
            }
        }
    }
}

fn single_line_amount(lines: &[JournalLine], account: u64) -> Option<Amount> {
    let mut matching = lines
        .iter()
        .filter(|line| line.account_id().as_u64() == account)
        .map(|line| line.amount());

    let amount = matching.next()?;
    matching.next().is_none().then_some(amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validation::{ValidationError, ValidationErrors};
    use crate::{CommittedAt, JournalEntry, TransactionAt, ValidatedJournalEntry};

    const 現金: u64 = 0x1000_FFFF_0001_0000;
    const 売上: u64 = 0x5000_0000_0001_0000;
    const 未払金: u64 = 0x2000_B000_0007_0000;
    const 土地: u64 = 0x1000_3D00_001A_0000;
    const 資本金: u64 = 0x3000_0000_0001_0000;
    const 普通預金: u64 = 0x1000_FE00_0003_0000;
    const 借入金: u64 = 0x2000_CF00_0005_0000;
    const 繰越利益剰余金: u64 = 0x3000_0000_0003_0000;
    const 水道光熱費: u64 = 0x4000_0000_0009_0000;

    fn 勘定(id: u64) -> AccountId {
        AccountId::new(id).expect("定義済みの勘定科目IDである")
    }

    fn 円(yen: i64) -> Amount {
        Amount::from_yen(yen).expect("非負の金額である")
    }

    fn 暦日(text: &str) -> CalendarDate {
        CalendarDate::parse(text).expect("正準文字列の暦日である")
    }

    fn 基準付きで構築する(
        debits: Vec<(u64, i64)>,
        credits: Vec<(u64, i64)>,
        supplements: Vec<Supplement>,
    ) -> Result<ValidatedJournalEntry, ValidationErrors> {
        let mut builder = JournalEntry::builder()
            .transacted_at(
                TransactionAt::parse_rfc3339("2026-11-13T02:19:00Z").expect("RFC3339の日時である"),
            )
            .committed_at(
                CommittedAt::parse_rfc3339("2026-11-13T02:20:00Z").expect("RFC3339の日時である"),
            );

        for (account, yen) in debits {
            builder = builder.debit(勘定(account), 円(yen));
        }

        for (account, yen) in credits {
            builder = builder.credit(勘定(account), 円(yen));
        }

        for supplement in supplements {
            builder = builder.supplement(supplement);
        }

        builder.build()
    }

    fn 備品の償却の基準(useful_life_months: u32) -> Supplement {
        Supplement::FixedAssetBasis(FixedAssetBasis::new(
            勘定(EQUIPMENT),
            暦日("2026-10-10"),
            useful_life_months,
        ))
    }

    fn 保険料の認識の基準() -> Supplement {
        Supplement::AccrualBasis(AccrualBasis::new(
            勘定(PREPAID_EXPENSES),
            勘定(INSURANCE_EXPENSES),
            RecognitionSchedule::EvenlyOverPeriod {
                amount: 円(120_000),
                start_on: 暦日("2026-07-10"),
                length: PeriodLength::Months(12),
            },
        ))
    }

    #[test]
    fn 付与順での保持() -> Result<(), Box<dyn std::error::Error>> {
        let 償却の基準 = 備品の償却の基準(60);
        let 認識の基準 = 保険料の認識の基準();

        let 検証済み = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000), (INSURANCE_EXPENSES, 120_000)],
            vec![(未払金, 1_000_000), (現金, 120_000)],
            vec![償却の基準, 認識の基準],
        )?;

        assert_eq!(
            検証済み.journal_entry().supplements(),
            &[償却の基準, 認識の基準]
        );

        let 逆順 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000), (INSURANCE_EXPENSES, 120_000)],
            vec![(未払金, 1_000_000), (現金, 120_000)],
            vec![認識の基準, 償却の基準],
        )?;

        assert_eq!(
            逆順.journal_entry().supplements(),
            &[認識の基準, 償却の基準]
        );
        assert_ne!(逆順.journal_entry(), 検証済み.journal_entry());

        Ok(())
    }

    #[test]
    fn 附随情報を付与しない仕訳() -> Result<(), Box<dyn std::error::Error>> {
        let 検証済み =
            基準付きで構築する(vec![(現金, 3_500)], vec![(売上, 3_500)], vec![])?;

        assert!(検証済み.journal_entry().supplements().is_empty());
        assert!(検証済み.warnings().is_empty());

        let 違反 = 基準付きで構築する(vec![(現金, 100)], vec![(売上, 200)], vec![])
            .expect_err("貸借が一致しない仕訳は拒否される");

        assert_eq!(
            違反.into_errors(),
            vec![ValidationError::BalanceMismatch {
                debit_total: 円(100),
                credit_total: 円(200),
            }]
        );

        Ok(())
    }

    #[test]
    fn 附随情報の内容の違いは等価性に反映される() -> Result<(), Box<dyn std::error::Error>> {
        let 六十か月 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(未払金, 1_000_000)],
            vec![備品の償却の基準(60)],
        )?;
        let 百二十か月 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(未払金, 1_000_000)],
            vec![備品の償却の基準(120)],
        )?;
        let もう一件 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(未払金, 1_000_000)],
            vec![備品の償却の基準(60)],
        )?;

        assert_ne!(六十か月.journal_entry(), 百二十か月.journal_entry());
        assert_eq!(六十か月.journal_entry(), もう一件.journal_entry());

        Ok(())
    }

    #[test]
    fn 期中取得の基準の受理() -> Result<(), Box<dyn std::error::Error>> {
        let 検証済み = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(未払金, 1_000_000)],
            vec![備品の償却の基準(60)],
        )?;

        assert!(検証済み.warnings().is_empty());
        assert_eq!(検証済み.journal_entry().supplements().len(), 1);

        Ok(())
    }

    #[test]
    fn 期首残高の基準の受理() -> Result<(), Box<dyn std::error::Error>> {
        let 備品の基準 = Supplement::FixedAssetBasis(
            FixedAssetBasis::new(勘定(EQUIPMENT), 暦日("2026-04-01"), 24)
                .with_already_depreciated(円(400_000)),
        );
        let 車両の基準 = Supplement::FixedAssetBasis(
            FixedAssetBasis::new(勘定(VEHICLES), 暦日("2026-04-01"), 36)
                .with_already_depreciated(円(100_000)),
        );

        let 検証済み = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000), (VEHICLES, 800_000)],
            vec![(ACCUMULATED_DEPRECIATION, 500_000), (資本金, 1_300_000)],
            vec![備品の基準, 車両の基準],
        )?;

        assert_eq!(
            検証済み.journal_entry().supplements(),
            &[備品の基準, 車両の基準]
        );

        Ok(())
    }

    #[test]
    fn 償却対象外の勘定科目の拒否() {
        let 違反 = 基準付きで構築する(
            vec![(土地, 5_000_000)],
            vec![(資本金, 5_000_000)],
            vec![Supplement::FixedAssetBasis(FixedAssetBasis::new(
                勘定(土地),
                暦日("2026-10-10"),
                60,
            ))],
        )
        .expect_err("土地は償却対象外である");

        assert_eq!(
            違反.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::NonDepreciableAsset {
                    account_id: 勘定(土地),
                },
            }]
        );
    }

    #[test]
    fn 償却済みの額と減価償却累計額の不一致の拒否() {
        let 不一致 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(ACCUMULATED_DEPRECIATION, 500_000), (資本金, 500_000)],
            vec![Supplement::FixedAssetBasis(
                FixedAssetBasis::new(勘定(EQUIPMENT), 暦日("2026-04-01"), 24)
                    .with_already_depreciated(円(400_000)),
            )],
        )
        .expect_err("償却済みの額の合計が貸方明細と一致しない");

        assert_eq!(
            不一致.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::AccumulatedDepreciationMismatch {
                    total_already_depreciated: 円(400_000),
                    accumulated_depreciation_credit: Some(円(500_000)),
                },
            }]
        );

        let 貸方明細なし = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(資本金, 1_000_000)],
            vec![Supplement::FixedAssetBasis(
                FixedAssetBasis::new(勘定(EQUIPMENT), 暦日("2026-04-01"), 24)
                    .with_already_depreciated(円(400_000)),
            )],
        )
        .expect_err("減価償却累計額の貸方明細がないのに償却済みの額がある");

        assert_eq!(
            貸方明細なし.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::AccumulatedDepreciationMismatch {
                    total_already_depreciated: 円(400_000),
                    accumulated_depreciation_credit: None,
                },
            }]
        );
    }

    #[test]
    fn 残存価額と償却済みの額が取得原価を超える拒否() {
        let 違反 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(ACCUMULATED_DEPRECIATION, 400_000), (資本金, 600_000)],
            vec![Supplement::FixedAssetBasis(
                FixedAssetBasis::new(勘定(EQUIPMENT), 暦日("2026-04-01"), 24)
                    .with_residual_value(円(700_000))
                    .with_already_depreciated(円(400_000)),
            )],
        )
        .expect_err("残存価額と償却済みの額の合計が取得原価を超える");

        assert_eq!(
            違反.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::ResidualAndDepreciatedExceedCost {
                    account_id: 勘定(EQUIPMENT),
                },
            }]
        );
    }

    #[test]
    fn 耐用月数ゼロの拒否() {
        let 違反 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(未払金, 1_000_000)],
            vec![備品の償却の基準(0)],
        )
        .expect_err("耐用月数は1以上である");

        assert_eq!(
            違反.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::InvalidUsefulLifeMonths {
                    useful_life_months: 0,
                },
            }]
        );
    }

    #[test]
    fn 資産の借方明細を欠く仕訳の拒否() {
        let 違反 = 基準付きで構築する(
            vec![(現金, 1_000_000)],
            vec![(資本金, 1_000_000)],
            vec![備品の償却の基準(60)],
        )
        .expect_err("備品の借方明細がない");

        assert_eq!(
            違反.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::AssetDebitLineMissing {
                    account_id: 勘定(EQUIPMENT),
                },
            }]
        );
    }

    fn 認識の基準(
        accrual_account: u64,
        counterpart_account: u64,
        schedule: RecognitionSchedule,
    ) -> Supplement {
        Supplement::AccrualBasis(AccrualBasis::new(
            勘定(accrual_account),
            勘定(counterpart_account),
            schedule,
        ))
    }

    #[test]
    fn 期間均等の基準の受理() -> Result<(), Box<dyn std::error::Error>> {
        let 検証済み = 基準付きで構築する(
            vec![(INSURANCE_EXPENSES, 120_000)],
            vec![(現金, 120_000)],
            vec![認識の基準(
                PREPAID_EXPENSES,
                INSURANCE_EXPENSES,
                RecognitionSchedule::EvenlyOverPeriod {
                    amount: 円(120_000),
                    start_on: 暦日("2026-07-10"),
                    length: PeriodLength::Months(12),
                },
            )],
        )?;

        assert_eq!(検証済み.journal_entry().supplements().len(), 1);

        Ok(())
    }

    #[test]
    fn 利息の基準の受理() -> Result<(), Box<dyn std::error::Error>> {
        let 検証済み = 基準付きで構築する(
            vec![(普通預金, 1_000_000)],
            vec![(借入金, 1_000_000)],
            vec![認識の基準(
                ACCRUED_EXPENSES,
                INTEREST_EXPENSES,
                RecognitionSchedule::Interest {
                    principal: 円(1_000_000),
                    annual_rate: Rate::new(6, 100)?,
                    start_on: 暦日("2026-04-01"),
                    convention: AccrualConvention::ByMonths,
                },
            )],
        )?;

        assert_eq!(検証済み.journal_entry().supplements().len(), 1);

        Ok(())
    }

    #[test]
    fn 固定の基準の受理() -> Result<(), Box<dyn std::error::Error>> {
        let 検証済み = 基準付きで構築する(
            vec![(ACCRUED_REVENUES, 8_000)],
            vec![(繰越利益剰余金, 8_000)],
            vec![認識の基準(
                ACCRUED_REVENUES,
                INTEREST_INCOME,
                RecognitionSchedule::Fixed { amount: 円(8_000) },
            )],
        )?;

        assert_eq!(検証済み.journal_entry().supplements().len(), 1);

        Ok(())
    }

    #[test]
    fn 経過勘定以外の勘定科目の拒否() {
        let 違反 = 基準付きで構築する(
            vec![(INSURANCE_EXPENSES, 120_000)],
            vec![(現金, 120_000)],
            vec![認識の基準(
                未払金,
                INSURANCE_EXPENSES,
                RecognitionSchedule::EvenlyOverPeriod {
                    amount: 円(120_000),
                    start_on: 暦日("2026-07-10"),
                    length: PeriodLength::Months(12),
                },
            )],
        )
        .expect_err("未払金は経過勘定科目ではない");

        assert_eq!(
            違反.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::NonAccrualAccount {
                    account_id: 勘定(未払金),
                },
            }]
        );
    }

    #[test]
    fn 経過勘定になりうる標準科目以外の拒否() {
        let 違反 = 基準付きで構築する(
            vec![(水道光熱費, 120_000)],
            vec![(現金, 120_000)],
            vec![認識の基準(
                PREPAID_EXPENSES,
                水道光熱費,
                RecognitionSchedule::EvenlyOverPeriod {
                    amount: 円(120_000),
                    start_on: 暦日("2026-07-10"),
                    length: PeriodLength::Months(12),
                },
            )],
        )
        .expect_err("水道光熱費は経過勘定の算定対象ではない");

        assert_eq!(
            違反.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::NonAccrualCounterpart {
                    account_id: 勘定(水道光熱費),
                },
            }]
        );
    }

    #[test]
    fn 費用と収益の組合せの誤りの拒否() {
        let 違反 = 基準付きで構築する(
            vec![(現金, 120_000)],
            vec![(RENT_EXPENSES, 120_000)],
            vec![認識の基準(
                UNEARNED_REVENUES,
                RENT_EXPENSES,
                RecognitionSchedule::EvenlyOverPeriod {
                    amount: 円(120_000),
                    start_on: 暦日("2026-07-10"),
                    length: PeriodLength::Months(12),
                },
            )],
        )
        .expect_err("前受収益に費用勘定は対応させられない");

        assert_eq!(
            違反.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::CounterpartCategoryMismatch {
                    accrual_account_id: 勘定(UNEARNED_REVENUES),
                    counterpart_account_id: 勘定(RENT_EXPENSES),
                },
            }]
        );
    }

    #[test]
    fn 金額・期間・利率が正でない拒否() -> Result<(), Box<dyn std::error::Error>> {
        let 金額ゼロ = 基準付きで構築する(
            vec![(INSURANCE_EXPENSES, 120_000)],
            vec![(現金, 120_000)],
            vec![認識の基準(
                PREPAID_EXPENSES,
                INSURANCE_EXPENSES,
                RecognitionSchedule::EvenlyOverPeriod {
                    amount: 円(0),
                    start_on: 暦日("2026-07-10"),
                    length: PeriodLength::Months(12),
                },
            )],
        )
        .expect_err("期間均等の金額は0より大きい");

        assert_eq!(
            金額ゼロ.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::ZeroAmount { amount: 円(0) },
            }]
        );

        let 月数ゼロ = 基準付きで構築する(
            vec![(INSURANCE_EXPENSES, 120_000)],
            vec![(現金, 120_000)],
            vec![認識の基準(
                PREPAID_EXPENSES,
                INSURANCE_EXPENSES,
                RecognitionSchedule::EvenlyOverPeriod {
                    amount: 円(120_000),
                    start_on: 暦日("2026-07-10"),
                    length: PeriodLength::Months(0),
                },
            )],
        )
        .expect_err("期間均等の月数は1以上");

        assert_eq!(
            月数ゼロ.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::InvalidPeriodLength { length: 0 },
            }]
        );

        let 元本ゼロの利息 = 基準付きで構築する(
            vec![(普通預金, 1_000_000)],
            vec![(借入金, 1_000_000)],
            vec![認識の基準(
                ACCRUED_EXPENSES,
                INTEREST_EXPENSES,
                RecognitionSchedule::Interest {
                    principal: 円(0),
                    annual_rate: Rate::new(6, 100)?,
                    start_on: 暦日("2026-04-01"),
                    convention: AccrualConvention::ByDays,
                },
            )],
        )
        .expect_err("利息の元本は0より大きい");

        assert_eq!(
            元本ゼロの利息.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::ZeroAmount { amount: 円(0) },
            }]
        );

        let 利率ゼロ = 基準付きで構築する(
            vec![(普通預金, 1_000_000)],
            vec![(借入金, 1_000_000)],
            vec![認識の基準(
                ACCRUED_EXPENSES,
                INTEREST_EXPENSES,
                RecognitionSchedule::Interest {
                    principal: 円(1_000_000),
                    annual_rate: Rate::ZERO,
                    start_on: 暦日("2026-04-01"),
                    convention: AccrualConvention::ByMonths,
                },
            )],
        )
        .expect_err("利息の年利率は0より大きい");

        assert_eq!(
            利率ゼロ.into_errors(),
            vec![ValidationError::Supplement {
                position: 0,
                violation: SupplementViolation::ZeroRate { rate: Rate::ZERO },
            }]
        );

        Ok(())
    }

    #[test]
    fn 複数の違反をまとめて報告() {
        let 違反 = 基準付きで構築する(
            vec![(土地, 5_000_000), (EQUIPMENT, 1_000_000)],
            vec![(資本金, 6_000_000)],
            vec![
                Supplement::FixedAssetBasis(FixedAssetBasis::new(
                    勘定(土地),
                    暦日("2026-10-10"),
                    60,
                )),
                備品の償却の基準(0),
            ],
        )
        .expect_err("2つの基準がどちらも違反である");

        assert_eq!(
            違反.into_errors(),
            vec![
                ValidationError::Supplement {
                    position: 0,
                    violation: SupplementViolation::NonDepreciableAsset {
                        account_id: 勘定(土地),
                    },
                },
                ValidationError::Supplement {
                    position: 1,
                    violation: SupplementViolation::InvalidUsefulLifeMonths {
                        useful_life_months: 0,
                    },
                },
            ]
        );
    }

    #[test]
    fn 附随情報の違反と貸借不一致の同時報告() {
        let 違反 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(未払金, 900_000)],
            vec![備品の償却の基準(0)],
        )
        .expect_err("貸借不一致と附随情報の違反がある");

        assert_eq!(
            違反.into_errors(),
            vec![
                ValidationError::BalanceMismatch {
                    debit_total: 円(1_000_000),
                    credit_total: 円(900_000),
                },
                ValidationError::Supplement {
                    position: 0,
                    violation: SupplementViolation::InvalidUsefulLifeMonths {
                        useful_life_months: 0,
                    },
                },
            ]
        );
    }

    #[test]
    fn 附随情報の違反は位置と種類を表示に含む() {
        let 違反 = 基準付きで構築する(
            vec![(EQUIPMENT, 1_000_000)],
            vec![(未払金, 1_000_000)],
            vec![備品の償却の基準(0)],
        )
        .expect_err("耐用月数は1以上である");

        assert_eq!(
            違反.to_string(),
            "1番目の附随情報: 耐用月数 0 は1以上でなければなりません"
        );
    }
}
