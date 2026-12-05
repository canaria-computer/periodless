/**
 * 台帳バインディング（append / verify / records）の例。
 */

import { describe, expect, it } from "vitest";
import { Ledger } from "../pkg/periodless_wasm.js";
import type { JournalEntryInput } from "../pkg/periodless_wasm.js";
import { failure_of, success_of } from "./support.ts";

const 現金 = "0x1000ffff00010000";
const 備品 = "0x10003f0000180000";
const 売上 = "0x5000000000010000";

function 仕訳入力(
  transaction_at: string,
  committed_at: string,
  debits: Array<[string, number]>,
  credits: Array<[string, number]>,
): JournalEntryInput {
  return {
    transaction_at,
    committed_at,
    debits: debits.map(([account_id, amount_sen]) => ({
      account_id,
      amount_sen,
    })),
    credits: credits.map(([account_id, amount_sen]) => ({
      account_id,
      amount_sen,
    })),
  };
}

describe("Ledger.append", () => {
  it("貸借が一致する仕訳を追記し、レコードハッシュを返す", () => {
    const ledger = new Ledger();
    const outcome = ledger.append(
      仕訳入力(
        "2026-11-13T02:19:00Z",
        "2026-11-13T02:20:00Z",
        [[現金, 350_000]],
        [[売上, 350_000]],
      ),
    );

    const success = success_of(outcome);

    expect(success.value.transaction_at).toBe("20261113T021900.000Z");
    expect(success.value.committed_at).toBe("20261113T022000.000Z");
    expect(success.value.previous_record_hash).toBe("0".repeat(64));
    expect(success.value.record_hash).toMatch(/^[0-9a-f]{64}$/);
    expect(success.value.warnings).toEqual([]);

    expect(success_of(ledger.verify()).type).toBe("success");

    ledger.free();
  });

  it("明細列を正規化順で保持する", () => {
    const ledger = new Ledger();
    const success = success_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T02:19:00Z",
          "2026-11-13T02:20:00Z",
          [
            [現金, 100_000],
            [備品, 900_000],
          ],
          [[売上, 1_000_000]],
        ),
      ),
    );

    expect(success.value.debits.map((line) => line.account_id)).toEqual([
      備品,
      現金,
    ]);

    ledger.free();
  });

  it("2^40円を超える合計を警告とともに受理する", () => {
    const ledger = new Ledger();
    const total_sen = 109_951_162_777_601;
    const success = success_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T02:19:00Z",
          "2026-11-13T02:20:00Z",
          [[現金, total_sen]],
          [[売上, total_sen]],
        ),
      ),
    );

    expect(success.value.warnings).toEqual([
      { kind: "large_total", total_sen },
    ]);

    ledger.free();
  });

  it("貸借が不一致の仕訳を追記前に拒否する", () => {
    const ledger = new Ledger();
    const failure = failure_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T02:19:00Z",
          "2026-11-13T02:20:00Z",
          [[現金, 350_000]],
          [[売上, 360_000]],
        ),
      ),
    );

    expect(failure.error).toEqual({
      kind: "validation",
      errors: [
        {
          kind: "balance_mismatch",
          debit_total_sen: 350_000,
          credit_total_sen: 360_000,
        },
      ],
    });

    expect(success_of(ledger.records()).records).toHaveLength(0);

    ledger.free();
  });

  it("側内で同一の勘定科目が重複する仕訳を追記前に拒否する", () => {
    const ledger = new Ledger();
    const failure = failure_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T02:19:00Z",
          "2026-11-13T02:20:00Z",
          [
            [現金, 100],
            [現金, 200],
          ],
          [[売上, 300]],
        ),
      ),
    );

    expect(failure.error.kind).toBe("validation");
    if (failure.error.kind !== "validation") return;
    expect(failure.error.errors).toEqual([
      { kind: "duplicate_account_within_debit", account_id: 現金 },
    ]);

    ledger.free();
  });

  it("コミット日時が直近のレコードより前の仕訳を拒否する", () => {
    const ledger = new Ledger();

    expect(
      ledger.append(
        仕訳入力(
          "2026-11-13T02:19:00Z",
          "2026-11-13T05:00:00Z",
          [[現金, 350_000]],
          [[売上, 350_000]],
        ),
      ).type,
    ).toBe("success");

    const failure = failure_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T06:19:00Z",
          "2026-11-13T04:59:59.999Z",
          [[現金, 1_000]],
          [[売上, 1_000]],
        ),
      ),
    );

    expect(failure.error).toEqual({
      kind: "ledger",
      reason: "commit_time_regression",
      index: undefined,
    });
    expect(success_of(ledger.records()).records).toHaveLength(1);

    ledger.free();
  });

  it("うるう秒の取引日時を追記前に拒否する", () => {
    const ledger = new Ledger();
    const failure = failure_of(
      ledger.append(
        仕訳入力(
          "2016-12-31T23:59:60Z",
          "2026-11-13T02:20:00Z",
          [[現金, 100]],
          [[売上, 100]],
        ),
      ),
    );

    expect(failure.error).toEqual({
      kind: "datetime",
      reason: "leap_second_unsupported",
      year: undefined,
    });

    ledger.free();
  });

  it("空の通信欄を追記前に拒否する", () => {
    const ledger = new Ledger();
    const failure = failure_of(
      ledger.append({
        transaction_at: "2026-11-13T02:19:00Z",
        committed_at: "2026-11-13T02:20:00Z",
        debits: [{ account_id: 現金, amount_sen: 100 }],
        credits: [{ account_id: 売上, amount_sen: 100 }],
        memo: "",
      }),
    );

    expect(failure.error).toEqual({
      kind: "memo",
      reason: "empty",
    });

    ledger.free();
  });

  it("正準表記でない勘定科目IDも受理する", () => {
    const ledger = new Ledger();
    const success = success_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T02:19:00Z",
          "2026-11-13T02:20:00Z",
          [["0x1000_FFFF_0001_0000", 100]],
          [[売上, 100]],
        ),
      ),
    );

    expect(success.value.debits[0].account_id).toBe(現金);

    ledger.free();
  });

  it("予約ビットが非ゼロの勘定科目IDを拒否する", () => {
    const ledger = new Ledger();
    const failure = failure_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T02:19:00Z",
          "2026-11-13T02:20:00Z",
          [["0x1001_FFFF_0001_0000", 100]],
          [[売上, 100]],
        ),
      ),
    );

    expect(failure.error).toEqual({
      kind: "account_id",
      reason: "reserved_bits_set",
      category: undefined,
    });

    ledger.free();
  });

  it("構造が不正な入力をinputとして拒否する", () => {
    const ledger = new Ledger();
    const failure = failure_of(
      ledger.append({ transaction_at: 42 } as unknown as JournalEntryInput),
    );

    expect(failure.error.kind).toBe("input");

    ledger.free();
  });
});

describe("Ledger.records", () => {
  it("全レコードを記帳順で返し、ハッシュの連鎖を保つ", () => {
    const ledger = new Ledger();

    const 一件目 = success_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T02:19:00Z",
          "2026-11-13T02:20:00Z",
          [[現金, 350_000]],
          [[売上, 350_000]],
        ),
      ),
    ).value;
    const 二件目 = success_of(
      ledger.append(
        仕訳入力(
          "2026-11-13T03:19:00Z",
          "2026-11-13T03:20:00Z",
          [[現金, 1_000]],
          [[売上, 1_000]],
        ),
      ),
    ).value;

    const records = success_of(ledger.records()).records;

    expect(records).toHaveLength(2);
    expect(records[0].transaction_at).toBe("20261113T021900.000Z");
    expect(records[1].transaction_at).toBe("20261113T031900.000Z");
    expect(records[0].record_hash).toBe(一件目.record_hash);
    expect(records[1].previous_record_hash).toBe(一件目.record_hash);
    expect(records[1].record_hash).toBe(二件目.record_hash);

    ledger.free();
  });
});
