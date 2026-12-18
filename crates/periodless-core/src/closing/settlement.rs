use super::{
    ClosingInputs,
    proration::{prorated_yen, truncate_to_yen},
};
use crate::general_ledger::is_debit_nature;
use crate::*;
use AccountId as A;
use ClosingAdjustmentKind as K;
use ClosingError as E;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Recognition {
    reference: BasisReference,
    basis: Supplement,
    cost: i128,
    posted: i128,
}

/// スナップショットから導出した、期末日に依存しない決算の基準。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosingBasis {
    snapshot: LedgerSnapshot,
    before: TrialBalance,
    recognition: Vec<Recognition>,
    unexplained: Vec<E>,
}

/// 記帳前に確認できる決算整理の試算結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosingPlan {
    pub closing_on: CalendarDate,
    pub before: TrialBalance,
    pub after: TrialBalance,
    pub records: Vec<JournalEntryRecord>,
}

/// 決算整理の前後の残高と、追記した仕訳の列。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosingRelease {
    pub closing_on: CalendarDate,
    pub before: TrialBalance,
    pub after: TrialBalance,
    pub records: Vec<JournalEntryRecord>,
    pub tip: RecordHash,
}

fn net(entry: &JournalEntry, a: A) -> i128 {
    let sum = |lines: &[JournalLine]| {
        lines
            .iter()
            .filter(|l| l.account_id() == a)
            .map(|l| i128::from(l.amount().as_sen()))
            .sum::<i128>()
    };
    let debit = sum(entry.debits()) - sum(entry.credits());
    if is_debit_nature(a) { debit } else { -debit }
}
fn requires_basis(a: A) -> bool {
    matches!(
        a,
        A::DEPRECIATION_EXPENSES
            | A::ACCUMULATED_DEPRECIATION
            | A::PREPAID_EXPENSES
            | A::ACCRUED_EXPENSES
            | A::UNEARNED_REVENUES
            | A::ACCRUED_REVENUES
            | A::RENT_EXPENSES
            | A::INSURANCE_EXPENSES
            | A::INTEREST_EXPENSES
            | A::SALARIES_EXPENSES
            | A::RENT_INCOME
            | A::INTEREST_INCOME
    )
}

impl ClosingBasis {
    /// 計上済みの金額を基準ごとに集計する。
    pub fn of(snapshot: &LedgerSnapshot) -> Result<Self, ClosingErrors> {
        let mut basis = Self {
            snapshot: snapshot.clone(),
            before: TrialBalance::of(snapshot).map_err(|e| ClosingErrors::new(vec![e.into()]))?,
            recognition: Vec::new(),
            unexplained: Vec::new(),
        };
        for record in snapshot.records() {
            basis
                .observe(record, false)
                .map_err(|e| ClosingErrors::new(vec![e]))?;
        }
        Ok(basis)
    }
    pub fn tip(&self) -> RecordHash {
        self.snapshot.tip()
    }
    /// 費用は借方、収益は貸方を正とする計上済み累計額（銭）。
    pub fn posted(&self, reference: BasisReference) -> Option<i128> {
        self.recognition
            .iter()
            .find(|r| r.reference == reference)
            .map(|r| r.posted)
    }
    fn observe(&mut self, record: &JournalEntryRecord, manual: bool) -> Result<(), E> {
        let hash = *record.record_hash();
        let entry = record.journal_entry();
        let mut explained = Vec::new();
        let mut counted = Vec::new();
        for (i, s) in entry.supplements().iter().enumerate() {
            let (reference, direct) = match s {
                Supplement::BasisPosting(p) => (p.basis(), false),
                Supplement::ClosingAdjustmentBasis(_) => continue,
                _ => {
                    let reference =
                        BasisReference::new(hash, u32::try_from(i).map_err(|_| E::Overflow)?);
                    let (cost, posted) = if let Supplement::FixedAssetBasis(f) = s {
                        (
                            entry
                                .debits()
                                .iter()
                                .find(|l| l.account_id() == f.asset())
                                .map_or(0, |l| i128::from(l.amount().as_sen())),
                            i128::from(f.already_depreciated().as_sen()),
                        )
                    } else {
                        (0, 0)
                    };
                    self.recognition.push(Recognition {
                        reference,
                        basis: *s,
                        cost,
                        posted,
                    });
                    (reference, true)
                }
            };
            let r = self
                .recognition
                .iter_mut()
                .rev()
                .find(|r| r.reference == reference)
                .ok_or(E::Overflow)?;
            match &r.basis {
                Supplement::FixedAssetBasis(_) => {
                    explained.push(A::ACCUMULATED_DEPRECIATION);
                    if !direct {
                        explained.push(A::DEPRECIATION_EXPENSES);
                    }
                }
                Supplement::AccrualBasis(a) => {
                    explained.extend([a.accrual_account(), a.counterpart_account()])
                }
                _ => continue,
            }
            if !counted.contains(&reference) {
                r.posted += net(entry, r.basis.profit_and_loss_account().ok_or(E::Overflow)?);
                counted.push(reference);
            }
        }
        for line in entry.debits().iter().chain(entry.credits()) {
            let account_id = line.account_id();
            if requires_basis(account_id) && !explained.contains(&account_id) {
                self.unexplained.push(E::UnexplainedPosting {
                    record_hash: (!manual).then_some(hash),
                    account_id,
                });
            }
        }
        Ok(())
    }
    /// 台帳を変更せずに決算整理を試算する。
    pub fn plan(&self, closing: Closing) -> Result<ClosingPlan, ClosingErrors> {
        let mut errors = closing.input_violations();
        let mut inputs = closing.into_inputs();
        let (Some(on), Some(at), Some(commit)) =
            (inputs.closing_on, inputs.transacted_at, inputs.committed_at)
        else {
            return Err(errors.into());
        };
        if self
            .snapshot
            .records()
            .last()
            .is_some_and(|r| r.journal_entry().committed_at() > &commit)
        {
            errors.push(E::CommitTimeRegression);
        }
        let mut basis = self.clone();
        let mut ledger = Ledger::from_snapshot(&self.snapshot);
        let mut totals = self.before.account_totals();
        for (entry_index, manual) in inputs.manual_entries.drain(..).enumerate() {
            let e = manual.journal_entry();
            let mut b = JournalEntry::builder()
                .transacted_at(at)
                .committed_at(commit);
            for l in e.debits() {
                b = b.debit(l.account_id(), l.amount());
            }
            for l in e.credits() {
                b = b.credit(l.account_id(), l.amount());
            }
            if let Some(m) = e.memo() {
                b = b.memo(m.clone());
            }
            for s in e.supplements() {
                b = b.supplement(*s);
            }
            match b.build() {
                Err(violations) => errors.push(E::ManualEntryRejected {
                    entry_index,
                    errors: violations,
                }),
                Ok(v) => match ledger.append(v) {
                    Ok(record) => {
                        if let Err(e) = basis.observe(&record, true) {
                            errors.push(e);
                        }
                        if let Err(e) = post(&mut totals, record.journal_entry()) {
                            errors.push(e);
                        }
                    }
                    Err(LedgerError::CommitTimeRegression) => {}
                    Err(err) => {
                        if let Some(reference) = rejected_reference(err) {
                            errors.push(E::ManualBasisPostingRejected {
                                entry_index,
                                reference,
                            });
                        }
                    }
                },
            }
        }
        errors.append(&mut basis.unexplained);
        let mut calc = Calculation {
            ledger,
            totals,
            on,
            at,
            commit,
            errors,
        };
        if let Err(e) = calc.adjust(&inputs, &basis.recognition) {
            calc.errors.push(e);
        }
        if !calc.errors.is_empty() {
            return Err(calc.errors.into());
        }
        let after = calc
            .totals
            .into_trial_balance()
            .map_err(|e| ClosingErrors::new(vec![e.into()]))?;
        Ok(ClosingPlan {
            closing_on: on,
            before: self.before.clone(),
            after,
            records: calc
                .ledger
                .records()
                .iter()
                .skip(self.snapshot.len())
                .cloned()
                .collect(),
        })
    }
}
type Totals = crate::trial_balance::AccountTotals;
fn post(t: &mut Totals, e: &JournalEntry) -> Result<(), E> {
    for l in e.debits() {
        t.post_debit(l.account_id(), l.amount())?;
    }
    for l in e.credits() {
        t.post_credit(l.account_id(), l.amount())?;
    }
    Ok(())
}
struct Calculation {
    ledger: Ledger,
    totals: Totals,
    on: CalendarDate,
    at: TransactionAt,
    commit: CommittedAt,
    errors: Vec<E>,
}

fn rejected_reference(error: LedgerError) -> Option<BasisReference> {
    match error {
        LedgerError::UnresolvedBasis {
            record_hash,
            position,
        }
        | LedgerError::BasisNotFound {
            record_hash,
            position,
        }
        | LedgerError::ProfitAndLossLineMismatch {
            record_hash,
            position,
            ..
        } => Some(BasisReference::new(record_hash, position)),
        _ => None,
    }
}
fn sen(n: i128) -> Result<Amount, E> {
    Amount::new(i64::try_from(n).map_err(|_| E::Overflow)?).map_err(|_| E::Overflow)
}
fn value(a: Amount) -> i128 {
    i128::from(a.as_sen())
}
impl Calculation {
    fn balance(&self, a: A) -> i128 {
        i128::from(self.totals.balance(&a))
    }
    fn transfer(&mut self, k: K, d: A, c: A, n: i128) -> Result<(), E> {
        self.emit(k, &[(d, n), (c, -n)], None)
    }
    fn emit(
        &mut self,
        k: K,
        lines: &[(A, i128)],
        reference: Option<BasisReference>,
    ) -> Result<(), E> {
        if lines.iter().all(|(_, n)| *n == 0) {
            return Ok(());
        }
        let title = match k {
            K::BankOverdraftTransfer => "当座借越の振替",
            K::OpeningMerchandiseTransfer => "期首商品棚卸高の振替",
            K::ClosingMerchandiseInventory => "期末商品棚卸高の記入",
            K::DoubtfulAccountsEstimate => "貸倒見積",
            K::Depreciation => "減価償却",
            K::SuppliesInventory => "貯蔵品棚卸",
            K::AccrualAdjustment => "経過勘定の整理",
            K::CashOverAndShortDisposal => "現金過不足の整理",
            K::IncomeTaxesAccrual => "法人税等の計上",
            K::PrepaidIncomeTaxesConsumption => "仮払法人税等の切崩し",
            K::ConsumptionTaxDetermination => "消費税の確定",
        };
        let mut b = JournalEntry::builder()
            .transacted_at(self.at)
            .committed_at(self.commit)
            .memo(Memo::new(title).map_err(|_| E::Overflow)?)
            .supplement(Supplement::ClosingAdjustmentBasis(
                ClosingAdjustmentBasis::new(k, self.on),
            ));
        if let Some(id) = reference {
            b = b.supplement(Supplement::BasisPosting(BasisPosting::new(id)));
        }
        for &(a, n) in lines {
            if n > 0 {
                b = b.debit(a, sen(n)?);
            } else if n < 0 {
                b = b.credit(a, sen(-n)?);
            }
        }
        let v = b
            .build()
            .map_err(|errors| E::AdjustmentEntryRejected { kind: k, errors })?;
        post(&mut self.totals, v.journal_entry())?;
        self.ledger.append(v).map_err(|_| E::CommitTimeRegression)?;
        Ok(())
    }
    fn adjust(&mut self, i: &ClosingInputs, rs: &[Recognition]) -> Result<(), E> {
        self.transfer(
            K::BankOverdraftTransfer,
            A::CHECKING_ACCOUNT,
            A::BANK_OVERDRAFT,
            (-self.balance(A::CHECKING_ACCOUNT)).max(0),
        )?;
        let opening = self.balance(A::MERCHANDISE);
        if let Some(end) = i.merchandise_inventory {
            self.transfer(
                K::OpeningMerchandiseTransfer,
                A::PURCHASES,
                A::MERCHANDISE,
                opening,
            )?;
            self.transfer(
                K::ClosingMerchandiseInventory,
                A::MERCHANDISE,
                A::PURCHASES,
                value(end),
            )?;
        } else if opening != 0 || self.balance(A::PURCHASES) != 0 {
            self.errors.push(E::MissingMerchandiseInventory);
        }
        self.estimate(i)?;
        for r in rs {
            if let Supplement::FixedAssetBasis(f) = &r.basis {
                self.depreciate(r, f)?;
            }
        }
        let supplies = self.balance(A::SUPPLIES);
        if let Some(end) = i.supplies_inventory {
            self.transfer(
                K::SuppliesInventory,
                A::SUPPLIES,
                A::SUPPLIES_EXPENSES,
                value(end) - supplies,
            )?;
        } else if supplies != 0 || self.balance(A::SUPPLIES_EXPENSES) != 0 {
            self.errors.push(E::MissingSuppliesInventory);
        }
        for r in rs {
            if let Supplement::AccrualBasis(a) = &r.basis {
                self.accrue(r, a)?;
            }
        }
        let cash = self.balance(A::CASH_OVER_AND_SHORT);
        self.transfer(
            K::CashOverAndShortDisposal,
            A::CASH_OVER_AND_SHORT,
            if cash > 0 {
                A::MISCELLANEOUS_INCOME
            } else {
                A::MISCELLANEOUS_LOSS
            },
            cash,
        )?;
        self.taxes(i)?;
        for account_id in [
            A::CASH_OVER_AND_SHORT,
            A::PREPAID_INCOME_TAXES,
            A::SUSPENSE_CONSUMPTION_TAX_RECEIVED,
            A::SUSPENSE_CONSUMPTION_TAX_PAID,
        ] {
            let balance = self.totals.balance(&account_id);
            if balance != 0 {
                self.errors.push(E::ResidualBalance {
                    account_id,
                    balance,
                });
            }
        }
        Ok(())
    }
    fn estimate(&mut self, i: &ClosingInputs) -> Result<(), E> {
        let mut target = 0;
        for account_id in [
            A::NOTES_RECEIVABLE,
            A::ELECTRONICALLY_RECORDED_MONETARY_CLAIMS,
            A::ACCOUNTS_RECEIVABLE,
            A::CREDIT_ACCOUNTS_RECEIVABLE,
        ] {
            let n = self.balance(account_id);
            if n <= 0 {
                continue;
            }
            if let Some((_, rate)) = i
                .doubtful_account_rates
                .iter()
                .find(|(a, _)| *a == account_id)
            {
                target += value(prorated_yen(
                    n,
                    rate.numerator().into(),
                    rate.denominator().into(),
                )?);
            } else {
                self.errors
                    .push(E::MissingDoubtfulAccountRate { account_id });
            }
        }
        let diff = truncate_to_yen(target - self.balance(A::ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS));
        self.transfer(
            K::DoubtfulAccountsEstimate,
            if diff > 0 {
                A::PROVISION_OF_ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS
            } else {
                A::REVERSAL_OF_ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS
            },
            A::ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS,
            diff,
        )
    }
    fn taxes(&mut self, i: &ClosingInputs) -> Result<(), E> {
        let prepaid = self.balance(A::PREPAID_INCOME_TAXES);
        if let Some(tax) = i.determined_income_taxes {
            if prepaid > value(tax) {
                self.errors.push(E::PrepaidIncomeTaxesRemain {
                    determined_income_taxes: tax,
                    prepaid_income_taxes: sen(prepaid)?,
                });
            } else {
                self.transfer(
                    K::IncomeTaxesAccrual,
                    A::INCOME_TAXES,
                    A::INCOME_TAXES_PAYABLE,
                    value(tax),
                )?;
                self.transfer(
                    K::PrepaidIncomeTaxesConsumption,
                    A::INCOME_TAXES_PAYABLE,
                    A::PREPAID_INCOME_TAXES,
                    prepaid.max(0),
                )?;
            }
        } else if prepaid != 0 {
            self.errors.push(E::MissingDeterminedIncomeTaxes);
        }
        let received = self.balance(A::SUSPENSE_CONSUMPTION_TAX_RECEIVED);
        let paid = self.balance(A::SUSPENSE_CONSUMPTION_TAX_PAID);
        self.emit(
            K::ConsumptionTaxDetermination,
            &[
                (A::SUSPENSE_CONSUMPTION_TAX_RECEIVED, received),
                (A::SUSPENSE_CONSUMPTION_TAX_PAID, -paid),
                (A::CONSUMPTION_TAX_PAYABLE, paid - received),
            ],
            None,
        )
    }
    fn depreciate(&mut self, r: &Recognition, f: &FixedAssetBasis) -> Result<(), E> {
        let life = f.useful_life_months();
        let months = f.start_on().months_until(self.on).min(life);
        let prior = value(f.already_depreciated());
        let target = prior
            + value(prorated_yen(
                r.cost - prior - value(f.residual_value()),
                months.into(),
                life.into(),
            )?);
        if target < r.posted {
            self.errors.push(E::DepreciationExceedsTarget {
                reference: r.reference,
                target: sen(target)?,
                posted: sen(r.posted)?,
            });
            return Ok(());
        }
        let n = truncate_to_yen(target - r.posted);
        self.emit(
            K::Depreciation,
            &[
                (A::DEPRECIATION_EXPENSES, n),
                (A::ACCUMULATED_DEPRECIATION, -n),
            ],
            Some(r.reference),
        )
    }
    fn accrue(&mut self, r: &Recognition, a: &AccrualBasis) -> Result<(), E> {
        let target = match a.schedule() {
            RecognitionSchedule::Fixed { .. } => return Ok(()),
            RecognitionSchedule::EvenlyOverPeriod {
                amount,
                start_on,
                length,
            } => {
                let (elapsed, total) = match length {
                    PeriodLength::Months(m) => (start_on.months_until(self.on), m),
                    PeriodLength::Days(d) => (start_on.days_until(self.on), d),
                };
                prorated_yen(value(amount), elapsed.min(total).into(), total.into())?
            }
            RecognitionSchedule::Interest {
                principal,
                annual_rate,
                start_on,
                convention,
            } => {
                let (elapsed, year) = match convention {
                    AccrualConvention::ByMonths => (start_on.months_until(self.on), 12),
                    AccrualConvention::ByDays => (start_on.days_until(self.on), 365),
                };
                prorated_yen(
                    value(principal),
                    i128::from(annual_rate.numerator()) * i128::from(elapsed),
                    i128::from(annual_rate.denominator()) * year,
                )?
            }
        };
        let counter = a.counterpart_account();
        let diff = truncate_to_yen(value(target) - r.posted);
        let n = if is_debit_nature(counter) {
            diff
        } else {
            -diff
        };
        self.emit(
            K::AccrualAdjustment,
            &[(counter, n), (a.accrual_account(), -n)],
            Some(r.reference),
        )
    }
}
