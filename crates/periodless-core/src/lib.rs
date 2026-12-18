#![cfg_attr(test, allow(non_ascii_idents, non_snake_case))]

//! 紙の複式簿記をデジタル化する会計コアライブラリ。
//!
//! 仕訳を不変なレコードとして台帳へ追記記録し、BLAKE3によるハッシュチェーンで
//! 履歴の完全性を検証する。システムは時計を持たず、取引日時・コミット日時は
//! すべて入力として与えられる。

mod account_id;
mod amount;
mod calendar_date;
mod closing;
mod datetime;
mod general_ledger;
mod journal_entry;
mod ledger;
mod ledger_snapshot;
mod memo;
mod rate;
mod record_hash;
mod supplement;
mod trial_balance;
mod validation;

pub use account_id::{AccountId, AccountIdError};
pub use amount::{Amount, AmountError};
pub use calendar_date::{CalendarDate, CalendarDateError};
pub use closing::{
    Closing, ClosingBasis, ClosingError, ClosingErrors, ClosingPlan, ClosingRelease,
};
pub use datetime::{CommittedAt, NormalizationError, TransactionAt};
pub use general_ledger::{
    AccountLedgerPage, GeneralLedger, GeneralLedgerError, LedgerPosting, LedgerPostingSide,
};
pub use journal_entry::{JournalEntry, JournalEntryBuilder, JournalLine, ValidatedJournalEntry};
pub use ledger::{JournalEntryRecord, Ledger, LedgerError};
pub use ledger_snapshot::LedgerSnapshot;
pub use memo::{Memo, MemoError};
pub use rate::{Rate, RateError};
pub use record_hash::RecordHash;
pub use supplement::{
    AccrualBasis, AccrualConvention, BasisPosting, BasisReference, ClosingAdjustmentBasis,
    ClosingAdjustmentKind, FixedAssetBasis, PeriodLength, RecognitionSchedule, Supplement,
    SupplementViolation,
};
pub use trial_balance::{TrialBalance, TrialBalanceError, TrialBalanceLine};
pub use validation::{ValidationError, ValidationErrors, ValidationWarning};
