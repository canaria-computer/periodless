/**
 * ブラウザで periodless-wasm を動かすデモ。
 *
 * `--target web` でビルドした `pkg-web` を直接インポートする。webターゲット
 * のグルーは非同期の初期化関数を提供するため、最初に `await init()` を
 * 呼ぶ。実行方法は README.md を参照のこと。
 */

import init, { Ledger } from "../pkg-web/periodless_wasm.js";
import { account_id_of, account_name_of } from "./accounts.ts";
import { format_yen_of } from "./format.ts";
import { error_message_of } from "./errors.ts";

await init();

const ledger = new Ledger();

function 記帳する(
  transaction_at: string,
  debit_name: string,
  credit_name: string,
  yen: number,
): void {
  const outcome = ledger.append({
    transaction_at,
    committed_at: transaction_at,
    debits: [{ account_id: account_id_of(debit_name), amount_sen: yen * 100 }],
    credits: [{
      account_id: account_id_of(credit_name),
      amount_sen: yen * 100,
    }],
  });

  if (outcome.type === "failure") {
    throw new Error(error_message_of(outcome.error));
  }
}

記帳する("2026-11-13T02:19:00Z", "現金", "資本金", 500_000);
記帳する("2026-11-13T03:19:00Z", "現金", "売上", 3_500);
記帳する("2026-11-13T04:19:00Z", "給料", "現金", 100_000);

if (ledger.verify().type === "failure") {
  throw new Error("ハッシュ連鎖の検証に失敗しました");
}

const pages = ledger.general_ledger();

if (pages.type === "failure") {
  throw new Error(error_message_of(pages.error));
}

const rows = pages.value.pages
  .map((page) => {
    const name = account_name_of(page.account_id);
    const amount = format_yen_of(page.closing_balance_sen);

    return `<tr><td>${name}</td><td style="text-align: right">${amount}</td></tr>`;
  })
  .join("\n");

const app = document.querySelector<HTMLDivElement>("#app");

if (app !== null) {
  app.innerHTML = `
    <table border="1" cellpadding="6">
      <thead>
        <tr><th>勘定科目</th><th>走査残高</th></tr>
      </thead>
      <tbody>
        ${rows}
      </tbody>
    </table>
  `;
}

ledger.free();
