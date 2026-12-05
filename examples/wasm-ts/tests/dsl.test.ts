/**
 * 仕訳DSLバインディング（parse / validate / print / amount_as_integer）と
 * 勘定科目IDの検証の例。
 */

import { describe, expect, it } from "vitest";
import {
  amount_as_integer,
  normalize_account_id,
  parse_description,
  print_description,
  validate_description,
} from "../pkg/periodless_wasm.js";
import { failure_of, success_of } from "./support.ts";

describe("parse_description", () => {
  it("明細行と両側の明細列を返す", () => {
    const outcome = parse_description("現金 100 / 売上 1000\n売掛金 20 /\n");

    const success = success_of(outcome);

    expect(success.value.lines).toHaveLength(2);
    expect(success.value.debits).toHaveLength(2);
    expect(success.value.credits).toHaveLength(1);
    expect(success.value.debits[0]).toEqual({
      account_name: "現金",
      amount_expression: "100",
    });
    expect(success.value.debits[1]).toEqual({
      account_name: "売掛金",
      amount_expression: "20",
    });
  });

  it("構文違反を行と種別とともに報告する", () => {
    const outcome = parse_description("現金 100 円 /\n");

    const failure = failure_of(outcome);

    if (failure.error.kind !== "syntax") {
      throw new Error("syntaxとして報告される");
    }

    expect(failure.error.line).toBe(1);
    expect(failure.error.violation).toBe("malformed_detail_line");
  });

  it("明細のない入力をmissing_detailで報告する", () => {
    const outcome = parse_description("   \n");

    const failure = failure_of(outcome);

    expect(failure.error).toEqual({
      kind: "syntax",
      line: 1,
      column: 1,
      violation: "missing_detail",
    });
  });
});

describe("validate_description", () => {
  it("0埋めの金額表現を警告する", () => {
    const outcome = validate_description("現金 0100 / 売上 100\n");

    const success = success_of(outcome);

    expect(success.warnings).toEqual([
      { kind: "zero_padded_amount", amount_expression: "0100" },
    ]);
  });

  it("省略行より前の両側の行がない違反を報告する", () => {
    const outcome = validate_description("現金 100 /\n");

    const failure = failure_of(outcome);

    expect(failure.error.kind).toBe("validation");
    if (failure.error.kind !== "validation") return;
    expect(failure.error.errors).toEqual([
      { kind: "omission_without_leading_complete_line", line: 1 },
    ]);
  });

  it("金額表現の連続する桁区切りを違反として報告する", () => {
    const outcome = validate_description("現金 1,.00 / 売上 1,000\n");

    const failure = failure_of(outcome);

    expect(failure.error.kind).toBe("validation");
    if (failure.error.kind !== "validation") return;
    expect(failure.error.errors).toEqual([
      { kind: "consecutive_separators", amount_expression: "1,.00" },
    ]);
  });

  it("金額表現の非正準な印字可能文字を違反として報告する", () => {
    const outcome = validate_description("現金 1,0;00 / 売上 1,000\n");

    const failure = failure_of(outcome);

    expect(failure.error.kind).toBe("validation");
    if (failure.error.kind !== "validation") return;
    expect(failure.error.errors).toEqual([
      {
        kind: "non_canonical_separator",
        amount_expression: "1,0;00",
        character: ";",
      },
    ]);
  });
});

describe("print_description", () => {
  it("桁区切りと幅を正規化する", () => {
    const outcome = print_description("現金 100 / 売上 1000\n売掛金 20 /\n");

    const success = success_of(outcome);

    expect(success.text).toBe("現金   100 / 売上 1,000\n売掛金  20 /\n");
  });

  it("整形結果は再解析して再び整形しても同一になる", () => {
    const 一回目 = success_of(print_description("現金 1.000 /\n")).text;
    const 二回目 = success_of(print_description(一回目)).text;

    expect(一回目).toBe("現金 1,000 /\n");
    expect(二回目).toBe(一回目);
  });
});

describe("amount_as_integer", () => {
  it("金額表現を数字列として解釈する", () => {
    expect(success_of(amount_as_integer("1,0;00")).value).toBe(1000);
    expect(success_of(amount_as_integer("9_9")).value).toBe(99);
    expect(success_of(amount_as_integer("100")).value).toBe(100);
  });

  it("64bit整数の範囲を超える金額表現をamount_overflowで報告する", () => {
    const outcome = amount_as_integer("9".repeat(40));

    expect(failure_of(outcome).error).toEqual({
      kind: "amount_overflow",
      amount_expression: "9".repeat(40),
    });
  });

  it("JavaScriptの安全な整数範囲を超える値をnumber_out_of_rangeで報告する", () => {
    const outcome = amount_as_integer("9007199254740992");

    const failure = failure_of(outcome);

    expect(failure.error.kind).toBe("number_out_of_range");
  });
});

describe("normalize_account_id", () => {
  it("正準表記と勘定区分、借方性質を返す", () => {
    const 現金 = success_of(normalize_account_id("0x1000_FFFF_0001_0000"));

    expect(現金.value).toEqual({
      account_id: "0x1000ffff00010000",
      category: "asset",
      debit_nature: true,
    });

    const 給料 = success_of(normalize_account_id("0x4000000000040000"));

    expect(給料.value).toEqual({
      account_id: "0x4000000000040000",
      category: "expense",
      debit_nature: true,
    });

    const 売上 = success_of(normalize_account_id("0x5000000000010000"));

    expect(売上.value).toEqual({
      account_id: "0x5000000000010000",
      category: "revenue",
      debit_nature: false,
    });
  });

  it("解析できない十六進表記をinvalid_hex_formatで報告する", () => {
    const outcome = normalize_account_id("16桁ではない");

    const failure = failure_of(outcome);

    expect(failure.error).toEqual({
      kind: "account_id",
      reason: "invalid_hex_format",
      category: undefined,
    });
  });

  it("未定義の勘定区分をundefined_categoryで報告する", () => {
    const outcome = normalize_account_id("0x7000_0000_0001_0000");

    const failure = failure_of(outcome);

    expect(failure.error).toEqual({
      kind: "account_id",
      reason: "undefined_category",
      category: 7,
    });
  });
});
