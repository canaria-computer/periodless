/**
 * 判別可能なユニオンとして報告されるエラーの表示用メッセージ。
 *
 * どの関数も例外を投げないため、呼び出し側は `type` / `kind` タグで
 * 成功と失敗を網羅的に扱う。ここでは、網羅チェックの定石である
 * `default`節の `never` 代入を使う。ユニオンに新しい種別が増えたとき、
 * この代入が型エラーになるため、対応漏れをコンパイル時に検出できる。
 */

import type {
  PeriodlessError,
  ValidationViolation,
  ValidationWarningDto,
} from "../pkg/periodless_wasm.js";
import { format_yen_of } from "./format.ts";

/**
 * エラー全体のメッセージを組み立てる。
 */
export function error_message_of(error: PeriodlessError): string {
  switch (error.kind) {
    case "syntax":
      return `構文エラー: ${error.line}行${error.column}列`;
    case "validation":
      return error.errors
        .map((violation) => violation_message_of(violation))
        .join("\n");
    case "amount":
      return error.reason === "negative"
        ? `金額 ${error.sen} 銭は負です`
        : "金額の算術が64bit整数の範囲を超えました";
    case "account_id":
      return error.reason === "undefined_category"
        ? `勘定区分 ${error.category} は定義済みではありません`
        : error.reason === "reserved_bits_set"
        ? "勘定科目IDの予約ビットが非ゼロです"
        : "勘定科目IDを十六進表記として解析できません";
    case "datetime":
      return `日時の正規化に失敗しました (${error.reason})`;
    case "memo":
      return "適用通信欄が空です";
    case "ledger":
      return `台帳の追記または検証に失敗しました (${error.reason})`;
    case "general_ledger":
      return "走査残高の算出が64bit整数の範囲を超えました";
    case "amount_overflow":
      return `金額表現 ${error.amount_expression} が64bit整数の範囲を超えました`;
    case "input":
      return `入力の構造が不正です: ${error.message}`;
    case "number_out_of_range":
      return error.message;
    default: {
      const _exhaustive: never = error;
      return "未知のエラーです";
    }
  }
}

/**
 * 検証違反1件のメッセージを組み立てる。
 */
export function violation_message_of(violation: ValidationViolation): string {
  switch (violation.kind) {
    case "missing_transaction_at":
      return "取引日時が設定されていません";
    case "missing_committed_at":
      return "コミット日時が設定されていません";
    case "omission_without_leading_complete_line":
      return `${violation.line}行目: 省略行より前に両側の明細を持つ行がありません`;
    case "duplicate_account_within_debit":
      return `借方で ${violation.account_id} が2回出現しています`;
    case "duplicate_account_within_credit":
      return `貸方で ${violation.account_id} が2回出現しています`;
    case "self_transaction":
      return "借方と貸方の明細列が一致しています（自己取引）";
    case "balance_mismatch":
      return `貸借が一致しません: 借方 ${violation.debit_total_sen} 銭、貸方 ${violation.credit_total_sen} 銭`;
    case "zero_total":
      return "合計金額が0です";
    case "total_overflow":
      return "合計金額が64bit整数の範囲を超えました";
    case "negative_amount":
      return "金額が負です";
    case "consecutive_separators":
      return `金額表現 ${violation.amount_expression} の桁区切りが連続しています`;
    case "non_canonical_separator":
      return `金額表現 ${violation.amount_expression} に使えない文字 ${violation.character} があります`;
    case "radix_prefixed_amount":
      return `金額表現 ${violation.amount_expression} は基数プレフィックス表記と混同されます`;
    default: {
      const _exhaustive: never = violation;
      return "未知の違反です";
    }
  }
}

/**
 * 警告1件のメッセージを組み立てる。
 */
export function warning_message_of(warning: ValidationWarningDto): string {
  switch (warning.kind) {
    case "account_name_ends_with_digit":
      return `勘定科目名 ${warning.account_name} の末尾が数字です`;
    case "large_total":
      return `合計 ${
        format_yen_of(warning.total_sen)
      } 円は2^40円を超えています`;
    case "zero_padded_amount":
      return `金額表現 ${warning.amount_expression} は0埋めされています`;
    default: {
      const _exhaustive: never = warning;
      return "未知の警告です";
    }
  }
}
