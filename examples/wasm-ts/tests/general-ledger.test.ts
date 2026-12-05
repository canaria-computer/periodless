/**
 * 総勘定元帳（general_ledger / account_page）と表示整形の例。
 */

import { describe, expect, it } from "vitest";
import { Ledger } from "../pkg/periodless_wasm.js";
import { format_yen_of } from "../src/format.ts";
import { success_of } from "./support.ts";

const 現金 = "0x1000ffff00010000";
const 売上 = "0x5000000000010000";

function 記帳する(
  ledger: Ledger,
  transaction_at: string,
  committed_at: string,
  debit_account: string,
  credit_account: string,
  amount_sen: number,
): void {
  const outcome = ledger.append({
    transaction_at,
    committed_at,
    debits: [{ account_id: debit_account, amount_sen }],
    credits: [{ account_id: credit_account, amount_sen }],
  });

  success_of(outcome);
}

describe("Ledger.general_ledger", () => {
  it("勘定科目IDの昇順でページを返し、走査残高を保持する", () => {
    const ledger = new Ledger();

    記帳する(
      ledger,
      "2026-11-13T02:19:00Z",
      "2026-11-13T02:20:00Z",
      現金,
      売上,
      350_000,
    );
    記帳する(
      ledger,
      "2026-11-13T03:19:00Z",
      "2026-11-13T03:20:00Z",
      現金,
      売上,
      1_000,
    );

    const pages = success_of(ledger.general_ledger()).value.pages;

    expect(pages.map((page) => page.account_id)).toEqual([現金, 売上]);

    const 現金のページ = pages[0];

    expect(現金のページ.postings).toHaveLength(2);
    expect(現金のページ.postings[0]).toEqual({
      transaction_at: "20261113T021900.000Z",
      transaction_id: success_of(ledger.records()).records[0].record_hash,
      side: "debit",
      amount_sen: 350_000,
      running_balance_sen: 350_000,
    });
    expect(現金のページ.postings[1].running_balance_sen).toBe(351_000);
    expect(現金のページ.total_debit_sen).toBe(351_000);
    expect(現金のページ.total_credit_sen).toBe(0);
    expect(現金のページ.closing_balance_sen).toBe(351_000);

    const 売上のページ = pages[1];

    expect(売上のページ.postings[0].side).toBe("credit");
    expect(売上のページ.closing_balance_sen).toBe(351_000);

    ledger.free();
  });

  it("転記のない勘定科目には空のページを返す", () => {
    const ledger = new Ledger();

    記帳する(
      ledger,
      "2026-11-13T02:19:00Z",
      "2026-11-13T02:20:00Z",
      現金,
      売上,
      350_000,
    );

    const page = success_of(ledger.account_page("0x10003f0000180000")).page;

    expect(page).toEqual({
      account_id: "0x10003f0000180000",
      postings: [],
      total_debit_sen: 0,
      total_credit_sen: 0,
      closing_balance_sen: 0,
    });

    ledger.free();
  });
});

describe("format_yen_of", () => {
  it("1銭単位の金額を表示用に整形する", () => {
    expect(format_yen_of(350_000)).toBe("3,500");
    expect(format_yen_of(100_050)).toBe("1,000.50");
    expect(format_yen_of(-250)).toBe("-2.50");
    expect(format_yen_of(0)).toBe("0");
    expect(format_yen_of(123_456_789_012_345)).toBe("1,234,567,890,123.45");
  });
});
