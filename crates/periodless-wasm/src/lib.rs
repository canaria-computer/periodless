//! 仕訳DSLと会計コアをTypeScriptから扱うためのWebAssemblyバインディング。
//!
//! `wasm-pack build` で生成されるTypeScript定義は、次の表現規約に従う。
//!
//! - **アウトカム**: 関数は例外を投げず、`type`タグ付きの判別可能なユニオン
//!   （`success` / `failure`）を返す。エラーは [`error::PeriodlessError`] の
//!   判別可能なユニオンに格納される。
//! - **勘定科目ID**: 64bit整数であり、定義済みのIDはJavaScriptの安全な整数
//!   範囲を超えるため、正準な十六進表記（`0x` + 16桁の小文字十六進）の文字列
//!   で表現する。
//! - **金額**: 1銭単位（0.01円）の数値。安全な整数範囲（±2^53-1銭）を超える
//!   値は `number_out_of_range` として拒否される。
//! - **日時**: 入力はRFC3339形式の文字列、出力は正準文字列
//!   `YYYYMMDDTHHMMSS.sssZ`。
//!
//! # Examples
//!
//! ```text
//! import init, { Ledger, parse_description } from "periodless-wasm";
//!
//! await init();
//!
//! const ledger = new Ledger();
//! const outcome = ledger.append({
//!     transaction_at: "2026-11-13T02:19:00Z",
//!     committed_at: "2026-11-13T02:20:00Z",
//!     debits: [{ account_id: "0x1000ffff00010000", amount_sen: 350_000 }],
//!     credits: [{ account_id: "0x5000000000010000", amount_sen: 350_000 }],
//! });
//!
//! if (outcome.type === "success") {
//!     console.log(outcome.value.record_hash);
//! }
//! ```
//!
//! モジュール構成は次の通りである。
//!
//! - [`dto`](crate::dto): TypeScriptへ露出するデータ転送オブジェクト。
//! - [`error`](crate::error): エラーの判別可能なユニオン。
//! - [`outcome`](crate::outcome): 成功値とエラーをまとめるアウトカム型。
//!
//! バインディングの公開関数は [`tsify::Ts`] 経由でのみJS境界を越えるため、
//! ホスト側でも構築関数とテストを実行できる。動作の検証は、構築関数の
//! ホストテストに加え、`examples/wasm-ts` のTypeScriptテストで行う。

#![cfg_attr(test, allow(non_ascii_idents, non_snake_case))]

mod dto;
mod error;
mod outcome;

use periodless_core::{
    Amount, CommittedAt, JournalEntry as CoreJournalEntry, Ledger as CoreLedger, Memo,
    TransactionAt, ValidatedJournalEntry,
};
use periodless_journal_dsl::{JournalEntryDescription, JournalEntryPrinter};
use tsify::Ts;
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::*;

use crate::dto::{
    AccountIdInfo, AccountLedgerPage, GeneralLedgerView, JournalEntryInput, RecordedEntry,
    account_id_from_hex, try_collect,
};
use crate::error::{PeriodlessError, validation_violations_from, validation_warnings_from};
use crate::outcome::{
    AccountIdOutcome, AccountPageOutcome, AmountIntegerOutcome, GeneralLedgerOutcome,
    LedgerAppendOutcome, LedgerRecordsOutcome, LedgerVerifyOutcome, ParseDescriptionOutcome,
    PrintDescriptionOutcome, ValidateDescriptionOutcome,
};

/// 仕訳DSLを構文解析する。
///
/// # Examples
///
/// ```text
/// const outcome = parse_description("現金 100 / 売上 1000\n売掛金 20 /\n");
/// if (outcome.type === "success") {
///     console.log(outcome.value.debits.length);
/// }
/// ```
#[wasm_bindgen]
pub fn parse_description(text: &str) -> Result<Ts<ParseDescriptionOutcome>, JsError> {
    ts_outcome(parse_description_outcome(text))
}

/// 仕訳DSLの既存検証規則を実行する。
#[wasm_bindgen]
pub fn validate_description(text: &str) -> Result<Ts<ValidateDescriptionOutcome>, JsError> {
    ts_outcome(validate_description_outcome(text))
}

/// 仕訳DSLを正規化して整形する。
#[wasm_bindgen]
pub fn print_description(text: &str) -> Result<Ts<PrintDescriptionOutcome>, JsError> {
    ts_outcome(print_description_outcome(text))
}

/// DSLの金額表現が表す整数値を返す。
///
/// 金額表現からASCII数字以外を除去し、残った数字列を十進整数として解釈する。
/// この規約は [`periodless_journal_dsl::DescribedDetail::amount_as_integer`]
/// に一致し、テストで一致を確認している。
#[wasm_bindgen]
pub fn amount_as_integer(expression: &str) -> Result<Ts<AmountIntegerOutcome>, JsError> {
    ts_outcome(amount_as_integer_outcome(expression))
}

/// 十六進表記の勘定科目IDを検証し、正準表記と勘定区分を返す。
#[wasm_bindgen]
pub fn normalize_account_id(hex: &str) -> Result<Ts<AccountIdOutcome>, JsError> {
    ts_outcome(normalize_account_id_outcome(hex))
}

/// 追記専用の仕訳台帳。
///
/// インスタンスは追記専用のコレクションを保持し、記帳済みの仕訳を変更または
/// 削除する操作を提供しない。総勘定元帳は [`Ledger::general_ledger`] が
/// 要求時に計算する導出ビューである。
#[wasm_bindgen]
pub struct Ledger {
    ledger: CoreLedger,
}

impl Default for Ledger {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl Ledger {
    /// 空の台帳を返す。
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            ledger: CoreLedger::new(),
        }
    }

    /// 検証済みの仕訳を追記する。
    ///
    /// コミット日時が直近のレコードより前である場合は追記を拒否する。
    /// 等しい場合は受理し、順序は到達順序による。
    pub fn append(
        &mut self,
        input: Ts<JournalEntryInput>,
    ) -> Result<Ts<LedgerAppendOutcome>, JsError> {
        let outcome = match input.to_rust() {
            Ok(entry_input) => append_to_ledger(&mut self.ledger, &entry_input),
            Err(error) => LedgerAppendOutcome::Failure {
                error: PeriodlessError::Input {
                    message: error.to_string(),
                },
            },
        };

        ts_outcome(outcome)
    }

    /// 保持する全レコードのハッシュを再計算し、連鎖と正規化順を確認する。
    pub fn verify(&self) -> Result<Ts<LedgerVerifyOutcome>, JsError> {
        let outcome = match self.ledger.verify() {
            Ok(()) => LedgerVerifyOutcome::Success {},
            Err(error) => LedgerVerifyOutcome::Failure {
                error: PeriodlessError::from(error),
            },
        };

        ts_outcome(outcome)
    }

    /// 保持する全レコード（記帳順）を返す。
    pub fn records(&self) -> Result<Ts<LedgerRecordsOutcome>, JsError> {
        let outcome = match try_collect(self.ledger.records().iter()) {
            Ok(records) => LedgerRecordsOutcome::Success { records },
            Err(error) => LedgerRecordsOutcome::Failure { error },
        };

        ts_outcome(outcome)
    }

    /// 台帳の全レコードから総勘定元帳を生成する。
    ///
    /// 各勘定ページの走査残高は、勘定区分の性質に応じた符号付きの値である。
    pub fn general_ledger(&self) -> Result<Ts<GeneralLedgerOutcome>, JsError> {
        let outcome = match periodless_core::GeneralLedger::of(&self.ledger) {
            Err(error) => GeneralLedgerOutcome::Failure {
                error: PeriodlessError::from(error),
            },
            Ok(view) => match GeneralLedgerView::try_from(&view) {
                Ok(value) => GeneralLedgerOutcome::Success { value },
                Err(error) => GeneralLedgerOutcome::Failure { error },
            },
        };

        ts_outcome(outcome)
    }

    /// 特定の勘定科目のページを抽出する。
    ///
    /// 台帳に一度も転記されていない勘定科目に対しては、転記行が空・借方合計
    /// ゼロ・貸方合計ゼロ・走査残高ゼロの空ページを返す。
    pub fn account_page(&self, account_id_hex: &str) -> Result<Ts<AccountPageOutcome>, JsError> {
        let outcome = match account_id_from_hex(account_id_hex) {
            Err(error) => AccountPageOutcome::Failure { error },
            Ok(account_id) => match periodless_core::GeneralLedger::of(&self.ledger) {
                Err(error) => AccountPageOutcome::Failure {
                    error: PeriodlessError::from(error),
                },
                Ok(view) => match AccountLedgerPage::try_from(&view.account(&account_id)) {
                    Ok(page) => AccountPageOutcome::Success { page },
                    Err(error) => AccountPageOutcome::Failure { error },
                },
            },
        };

        ts_outcome(outcome)
    }
}

/// アウトカムをJavaScriptの値へ変換する。
fn ts_outcome<O>(outcome: O) -> Result<Ts<O>, JsError>
where
    O: tsify::Tsify + serde::Serialize,
{
    outcome
        .into_ts()
        .map_err(|error| JsError::new(&error.to_string()))
}

/// 仕訳DSLの構文解析結果をアウトカムとして構築する。
fn parse_description_outcome(text: &str) -> ParseDescriptionOutcome {
    match JournalEntryDescription::parse(text) {
        Ok(description) => ParseDescriptionOutcome::Success {
            value: crate::dto::ParsedDescription::from(&description),
        },
        Err(error) => ParseDescriptionOutcome::Failure {
            error: PeriodlessError::syntax(error),
        },
    }
}

/// 仕訳DSLの検証結果をアウトカムとして構築する。
fn validate_description_outcome(text: &str) -> ValidateDescriptionOutcome {
    let description = match JournalEntryDescription::parse(text) {
        Ok(description) => description,
        Err(error) => {
            return ValidateDescriptionOutcome::Failure {
                error: PeriodlessError::syntax(error),
            };
        }
    };

    match description.validate() {
        Err(errors) => match validation_violations_from(&errors) {
            Ok(violations) => ValidateDescriptionOutcome::Failure {
                error: PeriodlessError::Validation { errors: violations },
            },
            Err(error) => ValidateDescriptionOutcome::Failure { error },
        },
        Ok(warnings) => match validation_warnings_from(&warnings) {
            Ok(list) => ValidateDescriptionOutcome::Success { warnings: list },
            Err(error) => ValidateDescriptionOutcome::Failure { error },
        },
    }
}

/// 仕訳DSLの整形結果をアウトカムとして構築する。
fn print_description_outcome(text: &str) -> PrintDescriptionOutcome {
    match JournalEntryDescription::parse(text) {
        Ok(description) => PrintDescriptionOutcome::Success {
            text: JournalEntryPrinter::new().print(&description),
        },
        Err(error) => PrintDescriptionOutcome::Failure {
            error: PeriodlessError::syntax(error),
        },
    }
}

/// DSLの金額表現の整数値をアウトカムとして構築する。
fn amount_as_integer_outcome(expression: &str) -> AmountIntegerOutcome {
    let digits: String = expression
        .chars()
        .filter(|character| character.is_ascii_digit())
        .collect();

    match digits.parse::<i64>() {
        Ok(value) => match crate::error::safe_sen(value) {
            Ok(safe) => AmountIntegerOutcome::Success { value: safe },
            Err(error) => AmountIntegerOutcome::Failure { error },
        },
        Err(_) => AmountIntegerOutcome::Failure {
            error: PeriodlessError::AmountOverflow {
                amount_expression: expression.to_owned(),
            },
        },
    }
}

/// 十六進表記の勘定科目IDの検証結果をアウトカムとして構築する。
fn normalize_account_id_outcome(hex: &str) -> AccountIdOutcome {
    match account_id_from_hex(hex) {
        Ok(account_id) => AccountIdOutcome::Success {
            value: AccountIdInfo::from(account_id),
        },
        Err(error) => AccountIdOutcome::Failure { error },
    }
}

/// 仕訳の入力から検証済みの仕訳を構築する。
///
/// すべての金額は、JavaScriptの安全な整数範囲に収まることを検証してから
/// ドメインの検証へ渡す。追記前に失敗させることで、台帳の状態と返り値が
/// 一致しなくなることを防ぐ。
fn build_validated_entry(
    input: &JournalEntryInput,
) -> Result<ValidatedJournalEntry, PeriodlessError> {
    let mut builder = CoreJournalEntry::builder()
        .transacted_at(TransactionAt::parse_rfc3339(&input.transaction_at)?)
        .committed_at(CommittedAt::parse_rfc3339(&input.committed_at)?);

    for line in &input.debits {
        builder = builder.debit(
            account_id_from_hex(&line.account_id)?,
            Amount::new(crate::error::safe_sen(line.amount_sen)?)?,
        );
    }

    for line in &input.credits {
        builder = builder.credit(
            account_id_from_hex(&line.account_id)?,
            Amount::new(crate::error::safe_sen(line.amount_sen)?)?,
        );
    }

    if let Some(memo) = &input.memo {
        builder = builder.memo(Memo::new(memo)?);
    }

    let validated = match builder.build() {
        Ok(value) => value,
        Err(errors) => {
            let violations = validation_violations_from(&errors)?;
            return Err(PeriodlessError::Validation { errors: violations });
        }
    };

    Ok(validated)
}

/// 仕訳を台帳へ追記し、その結果をアウトカムとして構築する。
fn append_to_ledger(ledger: &mut CoreLedger, input: &JournalEntryInput) -> LedgerAppendOutcome {
    let validated = match build_validated_entry(input) {
        Ok(value) => value,
        Err(error) => return LedgerAppendOutcome::Failure { error },
    };

    let warnings = match validation_warnings_from(validated.warnings()) {
        Ok(value) => value,
        Err(error) => return LedgerAppendOutcome::Failure { error },
    };

    match ledger.append(validated) {
        Ok(record) => match RecordedEntry::from_record(&record, warnings) {
            Ok(value) => LedgerAppendOutcome::Success { value },
            Err(error) => LedgerAppendOutcome::Failure { error },
        },
        Err(error) => LedgerAppendOutcome::Failure {
            error: PeriodlessError::from(error),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{AmountErrorReason, DatetimeErrorReason};
    use periodless_core::ValidationError;

    const 現金: &str = "0x1000ffff00010000";
    const 売上: &str = "0x5000000000010000";

    fn 仕訳入力(
        transaction_at: &str,
        committed_at: &str,
        debits: Vec<(&str, i64)>,
        credits: Vec<(&str, i64)>,
    ) -> JournalEntryInput {
        let lines = |lines: Vec<(&str, i64)>| {
            lines
                .into_iter()
                .map(|(account_id, amount_sen)| crate::dto::JournalLine {
                    account_id: account_id.to_owned(),
                    amount_sen,
                })
                .collect()
        };

        JournalEntryInput {
            transaction_at: transaction_at.to_owned(),
            committed_at: committed_at.to_owned(),
            debits: lines(debits),
            credits: lines(credits),
            memo: None,
        }
    }

    #[test]
    fn 構文解析は明細行と両側の明細列を返す() {
        let outcome = parse_description_outcome("現金 100 / 売上 1000\n売掛金 20 /\n");

        let ParseDescriptionOutcome::Success { value } = outcome else {
            panic!("構文解析は成功する")
        };

        assert_eq!(value.lines.len(), 2);
        assert_eq!(value.debits.len(), 2);
        assert_eq!(value.credits.len(), 1);
        assert_eq!(value.debits[0].account_name, "現金");
        assert_eq!(value.debits[0].amount_expression, "100");
        assert_eq!(value.debits[1].account_name, "売掛金");
    }

    #[test]
    fn 構文違反は行を保持して報告される() {
        let outcome = parse_description_outcome("現金 100 円 /\n");

        let ParseDescriptionOutcome::Failure { error } = outcome else {
            panic!("構文違反は失敗として報告される")
        };

        let PeriodlessError::Syntax {
            line,
            column: _,
            violation,
        } = error
        else {
            panic!("構文違反として報告される")
        };

        assert_eq!(line, 1);
        assert_eq!(violation, crate::error::ViolationType::MalformedDetailLine);
    }

    #[test]
    fn 明細のない入力はmissing_detailで報告される() {
        let outcome = parse_description_outcome("   \n");

        let ParseDescriptionOutcome::Failure { error } = outcome else {
            panic!("明細のない入力は失敗する")
        };

        assert_eq!(
            error,
            PeriodlessError::Syntax {
                line: 1,
                column: 1,
                violation: crate::error::ViolationType::MissingDetail,
            }
        );
    }

    #[test]
    fn 検証は0埋めの金額表現を警告する() {
        let outcome = validate_description_outcome("現金 0100 / 売上 100\n");

        assert_eq!(
            outcome,
            ValidateDescriptionOutcome::Success {
                warnings: vec![crate::error::ValidationWarningDto::ZeroPaddedAmount {
                    amount_expression: "0100".to_owned(),
                }]
            }
        );
    }

    #[test]
    fn 検証は省略行より前の両側の行がない違反を報告する() {
        let outcome = validate_description_outcome("現金 100 /\n");

        let ValidateDescriptionOutcome::Failure { error } = outcome else {
            panic!("省略行より前の両側の行がない入力は失敗する")
        };

        assert_eq!(
            error,
            PeriodlessError::Validation {
                errors: vec![
                    crate::error::ValidationViolation::OmissionWithoutLeadingCompleteLine {
                        line: 1
                    }
                ]
            }
        );
    }

    #[test]
    fn 整形は桁区切りと幅を正規化する() {
        let outcome = print_description_outcome("現金 100 / 売上 1000\n売掛金 20 /\n");

        assert_eq!(
            outcome,
            PrintDescriptionOutcome::Success {
                text: "現金   100 / 売上 1,000\n売掛金  20 /\n".to_owned(),
            }
        );
    }

    #[test]
    fn 金額表現の整数値は数字列として解釈される() {
        let outcome = amount_as_integer_outcome("1,0;00");

        assert_eq!(outcome, AmountIntegerOutcome::Success { value: 1000 });
    }

    #[test]
    fn i64の範囲を超える金額表現はamount_overflowで報告される() {
        let outcome = amount_as_integer_outcome(&"9".repeat(40));

        assert_eq!(
            outcome,
            AmountIntegerOutcome::Failure {
                error: PeriodlessError::AmountOverflow {
                    amount_expression: "9".repeat(40),
                }
            }
        );
    }

    #[test]
    fn 安全な整数範囲を超える金額表現はnumber_out_of_rangeで報告される() {
        let outcome = amount_as_integer_outcome("9007199254740992");

        assert!(matches!(
            outcome,
            AmountIntegerOutcome::Failure {
                error: PeriodlessError::NumberOutOfRange { .. }
            }
        ));
    }

    #[test]
    fn 金額表現の整数値はドメインの変換と一致する() {
        let expressions = ["1,0;00", "9_9", "100", "9007199254740991"];

        for expression in expressions {
            let text = format!("現金 {expression} /\n");
            let description = JournalEntryDescription::parse(&text).expect("構文違反はない");
            let detail = description.debits().next().expect("借方明細がある");
            let domain_value = detail.amount_as_integer();

            match amount_as_integer_outcome(expression) {
                AmountIntegerOutcome::Success { value } => {
                    assert_eq!(domain_value, Ok(value));
                }
                AmountIntegerOutcome::Failure { error } => {
                    assert!(domain_value.is_err(), "ドメインも失敗する: {error:?}");
                }
            }
        }
    }

    #[test]
    fn 勘定科目IDの検証は正準表記と勘定区分を返す() {
        let outcome = normalize_account_id_outcome("0x1000_FFFF_0001_0000");

        assert_eq!(
            outcome,
            AccountIdOutcome::Success {
                value: AccountIdInfo {
                    account_id: "0x1000ffff00010000".to_owned(),
                    category: crate::dto::AccountCategory::Asset,
                    debit_nature: true,
                }
            }
        );
    }

    #[test]
    fn 負の金額を含む仕訳は追記前に拒否される() {
        let mut ledger = CoreLedger::new();
        let outcome = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, -1)],
                vec![(売上, -1)],
            ),
        );

        assert_eq!(
            outcome,
            LedgerAppendOutcome::Failure {
                error: PeriodlessError::Amount {
                    reason: AmountErrorReason::Negative,
                    sen: Some(-1),
                }
            }
        );
        assert!(ledger.records().is_empty());
    }

    #[test]
    fn 安全な整数範囲を超える金額の仕訳は追記前に拒否される() {
        let mut ledger = CoreLedger::new();
        let outcome = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 9_007_199_254_740_992)],
                vec![(売上, 9_007_199_254_740_992)],
            ),
        );

        assert!(matches!(
            outcome,
            LedgerAppendOutcome::Failure {
                error: PeriodlessError::NumberOutOfRange { .. }
            }
        ));
        assert!(ledger.records().is_empty());
    }

    #[test]
    fn 貸借が一致する仕訳は追記される() {
        let mut ledger = CoreLedger::new();
        let outcome = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 350_000)],
                vec![(売上, 350_000)],
            ),
        );

        let LedgerAppendOutcome::Success { value } = outcome else {
            panic!("貸借が一致する仕訳は追記される")
        };

        assert_eq!(value.debits.len(), 1);
        assert_eq!(value.debits[0].amount_sen, 350_000);
        assert_eq!(value.transaction_at, "20261113T021900.000Z");
        assert_eq!(value.committed_at, "20261113T022000.000Z");
        assert_eq!(
            value.previous_record_hash,
            "0000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(value.record_hash.len(), 64);
        assert!(value.warnings.is_empty());
        assert!(ledger.verify().is_ok());
    }

    #[test]
    fn 巨額の合計は警告とともに追記される() {
        let mut ledger = CoreLedger::new();
        let 二の四十乗円を一銭超える = 109_951_162_777_601;
        let outcome = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 二の四十乗円を一銭超える)],
                vec![(売上, 二の四十乗円を一銭超える)],
            ),
        );

        let LedgerAppendOutcome::Success { value } = outcome else {
            panic!("巨額の合計は警告付きで受理される")
        };

        assert_eq!(
            value.warnings,
            vec![crate::error::ValidationWarningDto::LargeTotal {
                total_sen: 二の四十乗円を一銭超える,
            }]
        );
    }

    #[test]
    fn 貸借が不一致の仕訳は追記前に拒否される() {
        let mut ledger = CoreLedger::new();
        let outcome = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 350_000)],
                vec![(売上, 360_000)],
            ),
        );

        assert_eq!(
            outcome,
            LedgerAppendOutcome::Failure {
                error: PeriodlessError::Validation {
                    errors: vec![crate::error::ValidationViolation::BalanceMismatch {
                        debit_total_sen: 350_000,
                        credit_total_sen: 360_000,
                    }]
                }
            }
        );
        assert!(ledger.records().is_empty());
    }

    #[test]
    fn 側内の同一勘定科目の重複は追記前に拒否される() {
        let mut ledger = CoreLedger::new();
        let outcome = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 100), (現金, 200)],
                vec![(売上, 300)],
            ),
        );

        let LedgerAppendOutcome::Failure { error } = outcome else {
            panic!("重複する勘定科目は拒否される")
        };

        let PeriodlessError::Validation { errors } = error else {
            panic!("検証違反として報告される")
        };

        assert_eq!(
            errors,
            vec![
                crate::error::ValidationViolation::DuplicateAccountWithinDebit {
                    account_id: 現金.to_owned(),
                }
            ]
        );
        assert!(ledger.records().is_empty());
    }

    #[test]
    fn 過去のコミット日時の仕訳は追記を拒否される() {
        let mut ledger = CoreLedger::new();

        let 一件目 = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T05:00:00Z",
                vec![(現金, 350_000)],
                vec![(売上, 350_000)],
            ),
        );

        assert!(matches!(一件目, LedgerAppendOutcome::Success { .. }));

        let 二件目 = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T06:19:00Z",
                "2026-11-13T04:59:59.999Z",
                vec![(現金, 1_000)],
                vec![(売上, 1_000)],
            ),
        );

        assert_eq!(
            二件目,
            LedgerAppendOutcome::Failure {
                error: PeriodlessError::Ledger {
                    reason: crate::error::LedgerErrorReason::CommitTimeRegression,
                    index: None,
                    record_hash: None,
                    position: None,
                    account_id: None,
                    line_count: None,
                }
            }
        );
        assert_eq!(ledger.records().len(), 1);
    }

    #[test]
    fn うるう秒の入力は追記前に拒否される() {
        let mut ledger = CoreLedger::new();
        let outcome = append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2016-12-31T23:59:60Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 100)],
                vec![(売上, 100)],
            ),
        );

        assert_eq!(
            outcome,
            LedgerAppendOutcome::Failure {
                error: PeriodlessError::Datetime {
                    reason: DatetimeErrorReason::LeapSecondUnsupported,
                    year: None,
                }
            }
        );
    }

    #[test]
    fn 空の通信欄は追記前に拒否される() {
        let mut ledger = CoreLedger::new();
        let mut input = 仕訳入力(
            "2026-11-13T02:19:00Z",
            "2026-11-13T02:20:00Z",
            vec![(現金, 100)],
            vec![(売上, 100)],
        );
        input.memo = Some(String::new());

        let outcome = append_to_ledger(&mut ledger, &input);

        assert_eq!(
            outcome,
            LedgerAppendOutcome::Failure {
                error: PeriodlessError::Memo {
                    reason: crate::error::MemoErrorReason::Empty,
                }
            }
        );
    }

    #[test]
    fn レコードの列は記帳順で正準文字列とともに返される() {
        let mut ledger = CoreLedger::new();

        append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 350_000)],
                vec![(売上, 350_000)],
            ),
        );
        append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T03:19:00Z",
                "2026-11-13T03:20:00Z",
                vec![(現金, 1_000)],
                vec![(売上, 1_000)],
            ),
        );

        let records = try_collect::<_, crate::dto::JournalEntryRecord>(ledger.records().iter())
            .expect("安全な範囲の金額である");

        assert_eq!(records.len(), 2);
        assert_eq!(records[0].transaction_at, "20261113T021900.000Z");
        assert_eq!(records[1].transaction_at, "20261113T031900.000Z");
        assert_eq!(records[1].previous_record_hash, records[0].record_hash);
    }

    #[test]
    fn 総勘定元帳は勘定科目IDの昇順でページを返す() {
        let mut ledger = CoreLedger::new();

        append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 350_000)],
                vec![(売上, 350_000)],
            ),
        );

        let view = periodless_core::GeneralLedger::of(&ledger).expect("走査残高は範囲内である");
        let general_ledger_view =
            GeneralLedgerView::try_from(&view).expect("安全な範囲の金額である");

        assert_eq!(general_ledger_view.pages.len(), 2);
        assert_eq!(general_ledger_view.pages[0].account_id, 現金);
        assert_eq!(general_ledger_view.pages[1].account_id, 売上);
        assert_eq!(general_ledger_view.pages[0].closing_balance_sen, 350_000);
        assert_eq!(general_ledger_view.pages[1].closing_balance_sen, 350_000);
        assert_eq!(general_ledger_view.pages[0].total_debit_sen, 350_000);
        assert_eq!(general_ledger_view.pages[1].total_credit_sen, 350_000);
    }

    #[test]
    fn 未転記の勘定科目は空のページを返す() {
        let mut ledger = CoreLedger::new();

        append_to_ledger(
            &mut ledger,
            &仕訳入力(
                "2026-11-13T02:19:00Z",
                "2026-11-13T02:20:00Z",
                vec![(現金, 350_000)],
                vec![(売上, 350_000)],
            ),
        );

        let 備品 =
            account_id_from_hex("0x1000_3F00_0018_0000").expect("定義済みの勘定科目IDである");
        let view = periodless_core::GeneralLedger::of(&ledger).expect("走査残高は範囲内である");
        let page =
            AccountLedgerPage::try_from(&view.account(&備品)).expect("空のページは安全である");

        assert_eq!(
            page,
            AccountLedgerPage {
                account_id: "0x10003f0000180000".to_owned(),
                postings: vec![],
                total_debit_sen: 0,
                total_credit_sen: 0,
                closing_balance_sen: 0,
            }
        );
    }

    #[test]
    fn 検証違反はドメインの違反と一対一に詰め替えられる() {
        let errors = periodless_core::ValidationErrors::new(vec![
            ValidationError::SelfTransaction,
            ValidationError::ZeroTotal,
        ]);
        let violations = validation_violations_from(&errors).expect("表現できない違反はない");

        assert_eq!(
            violations,
            vec![
                crate::error::ValidationViolation::SelfTransaction {},
                crate::error::ValidationViolation::ZeroTotal {},
            ]
        );
    }
}
