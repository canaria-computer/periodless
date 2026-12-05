/**
 * 仕訳DSLのテキストから台帳への入力を組み立てる例。
 *
 * DSLの金額は円単位の整数として書かれているため、ここでは1銭単位への
 * 詰め替え（100倍）を行う。詰め替えの責務は利用側にあるというドメインの
 * 規約に従う。
 */

import {
  amount_as_integer,
  parse_description,
  validate_description,
} from "../pkg/periodless_wasm.js";
import type {
  DescribedDetail,
  JournalEntryInput,
  JournalLine,
} from "../pkg/periodless_wasm.js";
import { account_id_of } from "./accounts.ts";
import { error_message_of } from "./errors.ts";

/** 台帳に記帳したい仕訳の入力を表す。 */
export interface JournalSource {
  /** 仕訳DSLのテキスト。 */
  text: string;
  /** 取引日時（RFC3339）。 */
  transaction_at: string;
  /** コミット日時（RFC3339）。 */
  committed_at: string;
  /** 適用通信欄（省略可）。 */
  memo?: string;
}

/**
 * 仕訳DSLのテキストを、台帳への入力へ変換する。
 *
 * 構文違反や検証違反がある場合は例外を投げる。警告がある場合も入力は
 * 構築されるため、警告を確認したい呼び出し側は `validate_description`
 * を直接使う。
 */
export function journal_entry_input_of(
  source: JournalSource,
): JournalEntryInput {
  const parsed = parse_description(source.text);

  if (parsed.type === "failure") {
    throw new Error(error_message_of(parsed.error));
  }

  const validated = validate_description(source.text);

  if (validated.type === "failure") {
    throw new Error(error_message_of(validated.error));
  }

  const debits: JournalLine[] = [];
  const credits: JournalLine[] = [];

  for (const line of parsed.value.lines) {
    if (line.debit !== undefined) {
      debits.push(journal_line_of(line.debit));
    }

    if (line.credit !== undefined) {
      credits.push(journal_line_of(line.credit));
    }
  }

  return {
    transaction_at: source.transaction_at,
    committed_at: source.committed_at,
    debits,
    credits,
    memo: source.memo,
  };
}

/**
 * 一件の明細を、勘定科目マスターの引き当てと金額の詰め替えをして構築する。
 */
function journal_line_of(detail: DescribedDetail): JournalLine {
  const amount = amount_as_integer(detail.amount_expression);

  if (amount.type === "failure") {
    throw new Error(error_message_of(amount.error));
  }

  return {
    account_id: account_id_of(detail.account_name),
    amount_sen: amount.value * 100,
  };
}
