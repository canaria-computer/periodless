use crate::*;
use AccountId as A;
fn date(month: u8) -> CalendarDate {
    CalendarDate::new(2026, month, 30).unwrap()
}
fn closing() -> Closing {
    Closing::new()
        .closing_on(date(12))
        .transacted_at(TransactionAt::parse_rfc3339("2026-12-31T00:00:00Z").unwrap())
        .committed_at(CommittedAt::parse_rfc3339("2027-01-01T00:00:00Z").unwrap())
}
fn amount(n: i64) -> Amount {
    Amount::new(n).unwrap()
}
fn entry(d: A, c: A, n: i64) -> JournalEntryBuilder {
    JournalEntry::builder()
        .transacted_at(TransactionAt::parse_rfc3339("2026-01-01T00:00:00Z").unwrap())
        .committed_at(CommittedAt::parse_rfc3339("2026-01-01T00:00:00Z").unwrap())
        .debit(d, amount(n))
        .credit(c, amount(n))
}
fn ledger(d: A, c: A, n: i64) -> Ledger {
    let mut l = Ledger::new();
    l.append(entry(d, c, n).build().unwrap()).unwrap();
    l
}
fn balance(r: &ClosingRelease, a: A) -> i64 {
    r.after.line(&a).map_or(0, TrialBalanceLine::balance)
}
#[test]
fn 導出の決定性と不変性() {
    let l = ledger(A::CASH, A::CHECKING_ACCOUNT, 123);
    let s = l.snapshot();
    let b = ClosingBasis::of(&s).unwrap();
    assert_eq!(b, ClosingBasis::of(&s).unwrap());
    assert_eq!(s, l.snapshot());
}
#[test]
fn 識別子の保持() {
    let s = ledger(A::CASH, A::CHECKING_ACCOUNT, 123).snapshot();
    assert_eq!(ClosingBasis::of(&s).unwrap().tip(), s.tip());
}
#[test]
fn 自動算定の対象がない場合() {
    let r = Ledger::new().close(closing()).unwrap();
    assert_eq!(r.before, r.after);
    assert!(r.records.is_empty());
}
#[test]
fn 複数の違反のまとめて報告() {
    let mut l = ledger(A::PURCHASES, A::CASH, 100);
    l.append(entry(A::ACCOUNTS_RECEIVABLE, A::CASH, 200).build().unwrap())
        .unwrap();
    let old = l.clone();
    assert_eq!(l.close(closing()).unwrap_err().errors().len(), 2);
    assert_eq!(l, old);
}
#[test]
fn コミット日時が遡る場合は追記しない() {
    let mut l = ledger(A::CASH, A::CHECKING_ACCOUNT, 123);
    let old = l.clone();
    assert!(
        l.close(
            closing().committed_at(CommittedAt::parse_rfc3339("2025-01-01T00:00:00Z").unwrap())
        )
        .is_err()
    );
    assert_eq!(l, old);
}
#[test]
fn 違反がある場合は何も追記しない() {
    let mut l = ledger(A::MERCHANDISE, A::CHECKING_ACCOUNT, 123);
    let old = l.clone();
    assert!(l.close(closing()).is_err());
    assert_eq!(l, old);
}
#[test]
fn 当座預金の貸方残高の振替() {
    let r = ledger(A::CASH, A::CHECKING_ACCOUNT, 123)
        .close(closing())
        .unwrap();
    assert_eq!(balance(&r, A::BANK_OVERDRAFT), 123);
    assert_eq!(balance(&r, A::CHECKING_ACCOUNT), 0);
}
#[test]
fn 期首商品棚卸高の振替と期末商品棚卸高の記入() {
    let r = ledger(A::MERCHANDISE, A::CASH, 200)
        .close(closing().merchandise_inventory(amount(300)))
        .unwrap();
    assert_eq!(balance(&r, A::PURCHASES), -100);
    assert_eq!(r.records.len(), 2);
}
#[test]
fn 貸倒引当金の繰入() {
    let r = ledger(A::ACCOUNTS_RECEIVABLE, A::CASH, 33333300)
        .close(closing().doubtful_account_rate(A::ACCOUNTS_RECEIVABLE, Rate::new(1, 40).unwrap()))
        .unwrap();
    assert_eq!(balance(&r, A::ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS), 833300);
}
#[test]
fn 税額の計上と仮払法人税等の切崩し() {
    let r = ledger(A::PREPAID_INCOME_TAXES, A::CASH, 200)
        .close(closing().determined_income_taxes(amount(300)))
        .unwrap();
    assert_eq!(balance(&r, A::INCOME_TAXES_PAYABLE), 100);
}
fn insured() -> Ledger {
    let mut l = Ledger::new();
    l.append(
        entry(A::INSURANCE_EXPENSES, A::CASH, 120000)
            .supplement(Supplement::AccrualBasis(AccrualBasis::new(
                A::PREPAID_EXPENSES,
                A::INSURANCE_EXPENSES,
                RecognitionSchedule::EvenlyOverPeriod {
                    amount: amount(120000),
                    start_on: CalendarDate::new(2026, 7, 1).unwrap(),
                    length: PeriodLength::Months(12),
                },
            )))
            .build()
            .unwrap(),
    )
    .unwrap();
    l
}
#[test]
fn 期末日だけが異なる算定() {
    let b = ClosingBasis::of(&insured().snapshot()).unwrap();
    assert_ne!(
        b.plan(closing()).unwrap().after,
        b.plan(closing().closing_on(date(9))).unwrap().after
    );
}
#[test]
fn 参照を持つ複数の記帳の合計() {
    let mut l = insured();
    let id = BasisReference::new(l.snapshot().tip(), 0);
    for n in [100, 200] {
        l.append(
            entry(A::PREPAID_EXPENSES, A::INSURANCE_EXPENSES, n)
                .supplement(Supplement::BasisPosting(BasisPosting::new(id)))
                .build()
                .unwrap(),
        )
        .unwrap();
    }
    assert_eq!(
        ClosingBasis::of(&l.snapshot()).unwrap().posted(id),
        Some(119700)
    );
}
#[test]
fn 二期連続の決算で前払保険料と減価償却が過不足なく整理される() {
    let mut l = insured();
    l.append(
        entry(A::EQUIPMENT, A::CASH, 240000)
            .supplement(Supplement::FixedAssetBasis(FixedAssetBasis::new(
                A::EQUIPMENT,
                CalendarDate::new(2026, 7, 1).unwrap(),
                24,
            )))
            .build()
            .unwrap(),
    )
    .unwrap();
    let r = l.close(closing()).unwrap();
    assert_eq!(balance(&r, A::PREPAID_EXPENSES), 60000);
    assert_eq!(balance(&r, A::DEPRECIATION_EXPENSES), 60000);
    let r = l
        .close(closing().closing_on(CalendarDate::new(2027, 12, 31).unwrap()))
        .unwrap();
    assert_eq!(balance(&r, A::PREPAID_EXPENSES), 0);
    assert_eq!(balance(&r, A::DEPRECIATION_EXPENSES), 180000);
    l.verify().unwrap();
}
fn check(d: A, c: A, input: Closing, a: A, expected: i64) {
    let r = ledger(d, c, 300).close(input).unwrap();
    assert_eq!(balance(&r, a), expected);
}
fn reject(a: A, input: Closing) {
    let mut l = ledger(a, A::CASH, 300);
    let old = l.clone();
    assert!(l.close(input).is_err());
    assert_eq!(l, old);
}
fn tax(paid: i64, received: i64) -> ClosingRelease {
    let mut l = ledger(A::SUSPENSE_CONSUMPTION_TAX_PAID, A::CASH, paid);
    l.append(
        entry(A::CASH, A::SUSPENSE_CONSUMPTION_TAX_RECEIVED, received)
            .build()
            .unwrap(),
    )
    .unwrap();
    l.close(closing()).unwrap()
}
#[test]
fn 違反がある場合は追記しない() {
    reject(A::MERCHANDISE, closing())
}
#[test]
fn 当座預金の借方残高では振り替えない() {
    check(
        A::CHECKING_ACCOUNT,
        A::CASH,
        closing(),
        A::BANK_OVERDRAFT,
        0,
    )
}
#[test]
fn 決算リリースの作成() {
    let mut l = ledger(A::CASH, A::CHECKING_ACCOUNT, 100);
    let r = l.close(closing()).unwrap();
    assert_eq!(r.tip, l.snapshot().tip());
    assert_eq!(r.after, TrialBalance::of(&l.snapshot()).unwrap());
    assert_ne!(r.before, r.after)
}
#[test]
fn 現金の不足の整理() {
    check(
        A::CASH_OVER_AND_SHORT,
        A::CASH,
        closing(),
        A::MISCELLANEOUS_LOSS,
        300,
    )
}
#[test]
fn 現金の過剰の整理() {
    check(
        A::CASH,
        A::CASH_OVER_AND_SHORT,
        closing(),
        A::MISCELLANEOUS_INCOME,
        300,
    )
}
#[test]
fn 残高から直接決まる金額の銭() {
    assert_eq!(
        balance(
            &ledger(A::CASH, A::CASH_OVER_AND_SHORT, 101)
                .close(closing())
                .unwrap(),
            A::MISCELLANEOUS_INCOME
        ),
        101
    )
}
#[test]
fn 期末商品棚卸高がない場合の違反() {
    reject(A::PURCHASES, closing())
}
#[test]
fn 残高がない場合は算定しない() {
    assert!(
        ledger(A::CASH, A::LOANS_PAYABLE, 100)
            .close(closing())
            .unwrap()
            .records
            .is_empty()
    )
}
#[test]
fn 期末貯蔵品棚卸高が残高を上回る場合() {
    check(
        A::SUPPLIES,
        A::CASH,
        closing().supplies_inventory(amount(400)),
        A::SUPPLIES_EXPENSES,
        -100,
    )
}
#[test]
fn 期末貯蔵品棚卸高が残高を下回る場合() {
    check(
        A::SUPPLIES,
        A::CASH,
        closing().supplies_inventory(amount(200)),
        A::SUPPLIES_EXPENSES,
        100,
    )
}
#[test]
fn 期末貯蔵品棚卸高がない場合の違反() {
    reject(A::SUPPLIES_EXPENSES, closing())
}
#[test]
fn 貸倒引当金の戻入() {
    check(
        A::CASH,
        A::ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS,
        closing(),
        A::REVERSAL_OF_ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS,
        300,
    )
}
#[test]
fn 追加繰入額がゼロの場合() {
    assert!(
        ledger(A::NOTES_RECEIVABLE, A::ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS, 300)
            .close(closing().doubtful_account_rate(A::NOTES_RECEIVABLE, Rate::new(1, 1).unwrap()))
            .unwrap()
            .records
            .is_empty()
    )
}
#[test]
fn 見積率がない場合の違反() {
    reject(A::NOTES_RECEIVABLE, closing())
}
#[test]
fn 仮払法人税等がない場合の計上() {
    check(
        A::CASH,
        A::LOANS_PAYABLE,
        closing().determined_income_taxes(amount(500)),
        A::INCOME_TAXES_PAYABLE,
        500,
    )
}
#[test]
fn 確定額がない場合の違反() {
    reject(A::PREPAID_INCOME_TAXES, closing())
}
#[test]
fn 確定額が仮払残高を下回る場合の違反() {
    reject(
        A::PREPAID_INCOME_TAXES,
        closing().determined_income_taxes(amount(200)),
    )
}
#[test]
fn 仮受消費税が大きい場合() {
    assert_eq!(balance(&tax(330, 880), A::CONSUMPTION_TAX_PAYABLE), 550)
}
#[test]
fn 仮払消費税が大きい場合() {
    assert_eq!(balance(&tax(330, 220), A::CONSUMPTION_TAX_PAYABLE), -110)
}
#[test]
fn 同額の場合() {
    assert_eq!(balance(&tax(330, 330), A::CONSUMPTION_TAX_PAYABLE), 0)
}
#[test]
fn 両方の残高がない場合() {
    assert!(Ledger::new().close(closing()).unwrap().records.is_empty())
}
#[test]
fn 整理後に残高が残らないこと() {
    let r = tax(330, 880);
    assert_eq!(balance(&r, A::SUSPENSE_CONSUMPTION_TAX_PAID), 0);
    assert_eq!(balance(&r, A::SUSPENSE_CONSUMPTION_TAX_RECEIVED), 0)
}
#[test]
fn 基準のない保険料の支払の違反() {
    reject(A::INSURANCE_EXPENSES, closing())
}
#[test]
fn 参照のない前払費用への記帳の違反() {
    reject(A::PREPAID_EXPENSES, closing())
}
#[test]
fn 参照のない減価償却費への記帳の違反() {
    reject(A::DEPRECIATION_EXPENSES, closing())
}
#[test]
fn 基準で説明されている記帳は違反でない() {
    assert!(insured().close(closing()).is_ok())
}
#[test]
fn 手動の決算整理仕訳が自動算定に反映される() {
    check(
        A::CASH,
        A::CHECKING_ACCOUNT,
        closing().adjust(entry(A::CHECKING_ACCOUNT, A::CASH, 100).build().unwrap()),
        A::BANK_OVERDRAFT,
        200,
    )
}
#[test]
fn 根拠の付与() {
    let r = insured().close(closing()).unwrap();
    let e = r.records.first().unwrap().journal_entry();
    assert!(e.memo().is_some());
    assert!(
        e.supplements()
            .contains(&Supplement::ClosingAdjustmentBasis(
                ClosingAdjustmentBasis::new(ClosingAdjustmentKind::AccrualAdjustment, date(12))
            ))
    )
}
#[test]
fn 基準への記帳の参照の付与() {
    let mut l = insured();
    let id = BasisReference::new(l.snapshot().tip(), 0);
    l.close(closing()).unwrap();
    assert_eq!(
        ClosingBasis::of(&l.snapshot()).unwrap().posted(id),
        Some(60000)
    )
}
#[test]
fn 追記の順序() {
    let mut l = ledger(A::MERCHANDISE, A::CHECKING_ACCOUNT, 100);
    let r = l
        .close(
            closing()
                .adjust(entry(A::CASH_OVER_AND_SHORT, A::CASH, 200).build().unwrap())
                .merchandise_inventory(amount(300)),
        )
        .unwrap();
    let accounts: Vec<_> = r
        .records
        .iter()
        .map(|r| r.journal_entry().debits().first().unwrap().account_id())
        .collect();
    assert_eq!(
        accounts,
        [
            A::CASH_OVER_AND_SHORT,
            A::CHECKING_ACCOUNT,
            A::PURCHASES,
            A::MERCHANDISE,
            A::MISCELLANEOUS_LOSS
        ]
    )
}
fn july() -> CalendarDate {
    CalendarDate::new(2026, 7, 1).unwrap()
}
fn next() -> Closing {
    closing()
        .closing_on(CalendarDate::new(2027, 12, 31).unwrap())
        .transacted_at(TransactionAt::parse_rfc3339("2027-12-31T00:00:00Z").unwrap())
        .committed_at(CommittedAt::parse_rfc3339("2028-01-01T00:00:00Z").unwrap())
}
fn asset(residual: i64, prior: i64, life: u32) -> Ledger {
    let mut l = Ledger::new();
    let f = FixedAssetBasis::new(A::EQUIPMENT, july(), life)
        .with_residual_value(amount(residual))
        .with_already_depreciated(amount(prior));
    let mut b = JournalEntry::builder()
        .transacted_at(TransactionAt::parse_rfc3339("2026-07-01T00:00:00Z").unwrap())
        .committed_at(CommittedAt::parse_rfc3339("2026-07-01T00:00:00Z").unwrap())
        .debit(A::EQUIPMENT, amount(240000))
        .credit(A::CASH, amount(240000 - prior));
    if prior > 0 {
        b = b.credit(A::ACCUMULATED_DEPRECIATION, amount(prior));
    }
    l.append(
        b.supplement(Supplement::FixedAssetBasis(f))
            .build()
            .unwrap(),
    )
    .unwrap();
    l
}
#[test]
fn 期中取得の資産の初年度の償却() {
    assert_eq!(
        balance(
            &asset(0, 0, 24).close(closing()).unwrap(),
            A::DEPRECIATION_EXPENSES
        ),
        60000
    );
}
#[test]
fn 残存価額がある資産の償却() {
    assert_eq!(
        balance(
            &asset(40000, 0, 24).close(closing()).unwrap(),
            A::DEPRECIATION_EXPENSES
        ),
        50000
    );
}
#[test]
fn 期首残高の資産の償却() {
    assert_eq!(
        balance(
            &asset(0, 40000, 24).close(closing()).unwrap(),
            A::DEPRECIATION_EXPENSES
        ),
        50000
    );
}
#[test]
fn 耐用月数の満了() {
    let mut l = asset(0, 0, 4);
    assert_eq!(
        balance(&l.close(closing()).unwrap(), A::DEPRECIATION_EXPENSES),
        240000
    );
    assert!(l.close(next()).unwrap().records.is_empty());
}
#[test]
fn 計上済みの償却額が目標を超える場合の違反() {
    let mut l = asset(0, 0, 24);
    let id = BasisReference::new(l.snapshot().tip(), 0);
    let e = entry(A::DEPRECIATION_EXPENSES, A::ACCUMULATED_DEPRECIATION, 70000)
        .supplement(Supplement::BasisPosting(BasisPosting::new(id)))
        .build()
        .unwrap();
    assert!(matches!(
        l.close(closing().adjust(e)).unwrap_err().errors(),
        [ClosingError::DepreciationExceedsTarget { .. }]
    ));
}
fn accrue(d: A, c: A, a: A, p: A, s: RecognitionSchedule) -> Ledger {
    let mut l = Ledger::new();
    l.append(
        entry(d, c, 120000)
            .supplement(Supplement::AccrualBasis(AccrualBasis::new(a, p, s)))
            .build()
            .unwrap(),
    )
    .unwrap();
    l
}
fn even(length: PeriodLength) -> RecognitionSchedule {
    RecognitionSchedule::EvenlyOverPeriod {
        amount: amount(120000),
        start_on: july(),
        length,
    }
}
#[test]
fn 前払保険料の第1期の整理() {
    assert_eq!(
        balance(&insured().close(closing()).unwrap(), A::PREPAID_EXPENSES),
        60000
    );
}
#[test]
fn 前払保険料の第2期の整理() {
    let mut l = insured();
    l.close(closing()).unwrap();
    assert_eq!(
        balance(&l.close(next()).unwrap(), A::INSURANCE_EXPENSES),
        120000
    );
}
#[test]
fn 前受収益の整理() {
    let mut l = accrue(
        A::CASH,
        A::RENT_INCOME,
        A::UNEARNED_REVENUES,
        A::RENT_INCOME,
        even(PeriodLength::Months(12)),
    );
    assert_eq!(
        balance(&l.close(closing()).unwrap(), A::UNEARNED_REVENUES),
        60000
    );
}
#[test]
fn 期首残高の前払費用の整理() {
    let mut l = accrue(
        A::PREPAID_EXPENSES,
        A::CASH,
        A::PREPAID_EXPENSES,
        A::INSURANCE_EXPENSES,
        even(PeriodLength::Months(6)),
    );
    assert_eq!(
        balance(&l.close(closing()).unwrap(), A::PREPAID_EXPENSES),
        0
    );
}
#[test]
fn 日数で指定した期間均等の整理() {
    let mut l = accrue(
        A::INSURANCE_EXPENSES,
        A::CASH,
        A::PREPAID_EXPENSES,
        A::INSURANCE_EXPENSES,
        even(PeriodLength::Days(60)),
    );
    assert_eq!(
        balance(
            &l.close(closing().closing_on(date(7))).unwrap(),
            A::PREPAID_EXPENSES
        ),
        60000
    );
}
#[test]
fn 固定の基準では整理しない() {
    let mut l = accrue(
        A::ACCRUED_REVENUES,
        A::RENT_INCOME,
        A::ACCRUED_REVENUES,
        A::RENT_INCOME,
        RecognitionSchedule::Fixed {
            amount: amount(120000),
        },
    );
    assert!(l.close(closing()).unwrap().records.is_empty());
}
fn loan() -> Ledger {
    accrue(
        A::ORDINARY_DEPOSIT,
        A::LOANS_PAYABLE,
        A::ACCRUED_EXPENSES,
        A::INTEREST_EXPENSES,
        RecognitionSchedule::Interest {
            principal: amount(120000),
            annual_rate: Rate::new(1, 10).unwrap(),
            start_on: CalendarDate::new(2026, 1, 1).unwrap(),
            convention: AccrualConvention::ByMonths,
        },
    )
}
#[test]
fn 未払利息の整理() {
    assert_eq!(
        balance(&loan().close(closing()).unwrap(), A::ACCRUED_EXPENSES),
        12000
    );
}
fn pay(a: A) -> ClosingRelease {
    let mut l = loan();
    let id = BasisReference::new(l.snapshot().tip(), 0);
    l.close(closing()).unwrap();
    let e = entry(a, A::CASH, 12000)
        .committed_at(CommittedAt::parse_rfc3339("2027-10-31T00:00:00Z").unwrap())
        .supplement(Supplement::BasisPosting(BasisPosting::new(id)))
        .build()
        .unwrap();
    l.append(e).unwrap();
    l.close(next()).unwrap()
}
#[test]
fn 利息を費用勘定から支払った翌期の整理() {
    assert!(pay(A::INTEREST_EXPENSES).records.is_empty());
}
#[test]
fn 利息を経過勘定から支払った翌期の整理() {
    let r = pay(A::ACCRUED_EXPENSES);
    assert_eq!(r.records.len(), 1);
    assert_eq!(balance(&r, A::ACCRUED_EXPENSES), 12000);
}
fn reason(m: u8) -> ClosingAdjustmentBasis {
    ClosingAdjustmentBasis::new(ClosingAdjustmentKind::Depreciation, date(m))
}
#[test]
fn 決算整理の根拠の保持() {
    assert_eq!(reason(12).kind(), ClosingAdjustmentKind::Depreciation);
    assert_eq!(reason(12).closing_on(), date(12));
}
#[test]
fn 種類と期末日の違いが等価性に反映される() {
    assert_ne!(reason(12), reason(11));
    assert_ne!(
        reason(12),
        ClosingAdjustmentBasis::new(ClosingAdjustmentKind::AccrualAdjustment, date(12))
    );
}
#[test]
fn レコードハッシュへの反映() {
    let hash = |m| {
        Ledger::new()
            .append(
                entry(A::CASH, A::LOANS_PAYABLE, 300)
                    .supplement(Supplement::ClosingAdjustmentBasis(reason(m)))
                    .build()
                    .unwrap(),
            )
            .unwrap()
    };
    assert_ne!(hash(11).record_hash(), hash(12).record_hash());
}
#[test]
fn 戻入は絶対額の一円未満を切り捨てる() {
    let r = ledger(A::CASH, A::ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS, 199)
        .close(closing())
        .unwrap();
    assert_eq!(
        balance(&r, A::REVERSAL_OF_ALLOWANCE_FOR_DOUBTFUL_ACCOUNTS),
        100
    );
}
