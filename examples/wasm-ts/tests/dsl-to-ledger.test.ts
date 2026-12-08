/**
 * 仕訳DSLのテキストから総勘定元帳までをつなぐ、アプリケーション層の
 * 統合的な例。
 */

import { describe, expect, it } from "vitest";
import { account_id_of, account_name_of } from "../src/accounts.ts";
import { error_message_of } from "../src/errors.ts";
import { format_yen_of } from "../src/format.ts";
import { journal_entry_input_of } from "../src/journal.ts";
import { Book } from "../src/ledger.ts";

const 現金 = account_id_of("現金");
const 売上 = account_id_of("売上");
const 給料 = account_id_of("給料");
const 所得税預り金 = account_id_of("所得税預り金");

describe("DSLから台帳までのパイプライン", () => {
  it("給与支払の仕訳を記帳し、総勘定元帳を表示する", () => {
    const book = new Book();

    const input = journal_entry_input_of({
      text: "給料 400000 / 所得税預り金 30000\n   /現金 370000\n",
      transaction_at: "2026-11-25T09:00:00Z",
      committed_at: "2026-11-25T09:05:00Z",
      memo: "11月分の給与支払",
    });

    const recorded = book.record(input);

    expect(recorded.warnings).toEqual([]);
    expect(recorded.debits).toEqual([
      { account_id: 給料, amount_sen: 40_000_000 },
    ]);
    expect(recorded.credits.map((line) => line.account_id)).toEqual([
      現金,
      所得税預り金,
    ]);

    book.verify();

    const pages = book.general_ledger();

    expect(pages.map((page) => page.account_id)).toEqual([
      現金,
      所得税預り金,
      給料,
    ]);

    const 現金のページ = book.account_page(現金);

    expect(現金のページ.closing_balance_sen).toBe(-37_000_000);

    const 表示 = pages
      .map(
        (page) =>
          `${account_name_of(page.account_id)}: ${
            format_yen_of(page.closing_balance_sen)
          } 円`,
      )
      .join("\n");

    expect(表示).toBe(
      [
        "現金: -370,000 円",
        "所得税預り金: 30,000 円",
        "給料: 400,000 円",
      ].join("\n"),
    );

    expect(book.records()).toHaveLength(1);

    book.free();
  });

  it("複数の仕訳を記帳しても検証が通る", () => {
    const book = new Book();

    book.record(
      journal_entry_input_of({
        text: "売上 3500 / 現金 3500\n",
        transaction_at: "2026-11-13T02:19:00Z",
        committed_at: "2026-11-13T02:20:00Z",
      }),
    );
    book.record(
      journal_entry_input_of({
        text: "現金 1000 / 受取利息 1000\n",
        transaction_at: "2026-11-13T03:19:00Z",
        committed_at: "2026-11-13T03:20:00Z",
      }),
    );

    book.verify();

    const 現金のページ = book.account_page(現金);

    expect(現金のページ.closing_balance_sen).toBe(-250_000);
    expect(account_name_of(売上)).toBe("売上");

    book.free();
  });

  it("検証違反のあるDSLは例外として報告される", () => {
    const book = new Book();

    expect(() =>
      journal_entry_input_of({
        text: "現金 1,.00 / 売上 1,000\n",
        transaction_at: "2026-11-13T02:19:00Z",
        committed_at: "2026-11-13T02:20:00Z",
      })
    ).toThrowError(/桁区切りが連続/);

    expect(() =>
      journal_entry_input_of({
        text: "現金 100 /\n",
        transaction_at: "2026-11-13T02:19:00Z",
        committed_at: "2026-11-13T02:20:00Z",
      })
    ).toThrowError(/省略行より前/);

    expect(() =>
      book.record(
        journal_entry_input_of({
          text: "現金 100 / 売上 100\n",
          transaction_at: "2026-11-13T02:19:00Z",
          committed_at: "2026-11-13T02:20:00Z",
          memo: "",
        }),
      )
    ).toThrowError(/通信欄が空/);

    book.free();
  });

  it("貸借不一致の仕訳は台帳の層で拒否される", () => {
    const book = new Book();

    const input = {
      transaction_at: "2026-11-13T02:19:00Z",
      committed_at: "2026-11-13T02:20:00Z",
      debits: [{ account_id: 現金, amount_sen: 350_000 }],
      credits: [{ account_id: 売上, amount_sen: 360_000 }],
    };

    expect(() => book.record(input)).toThrowError(/貸借が一致しません/);

    expect(book.records()).toHaveLength(0);

    book.free();
  });

  it("エラーメッセージの組み立ては網羅的である", () => {
    expect(
      error_message_of({
        kind: "syntax",
        line: 1,
        column: 2,
        violation: "missing_detail",
      }),
    ).toBe("構文エラー: 1行2列");
  });
});
