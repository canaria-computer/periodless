/**
 * 台帳を扱うアプリケーション層の例。
 *
 * バインディングは例外を投げないため、この層でアウトカムの`failure`を
 * 例外へ変換する。アプリケーションの都合に合わせて、ユニオンのまま
 * 扱ってもよい。
 */

import { Ledger as WasmLedger } from "../pkg/periodless_wasm.js";
import type {
  AccountLedgerPage,
  JournalEntryInput,
  JournalEntryRecord,
  RecordedEntry,
} from "../pkg/periodless_wasm.js";
import { error_message_of } from "./errors.ts";

/**
 * 追記専用の仕訳台帳を保持し、会計コアの操作を例外で扱うファサード。
 */
export class Book {
  private readonly ledger: WasmLedger;

  constructor() {
    this.ledger = new WasmLedger();
  }

  /**
   * 検証済みの仕訳を追記する。
   */
  record(input: JournalEntryInput): RecordedEntry {
    const outcome = this.ledger.append(input);

    if (outcome.type === "failure") {
      throw new Error(error_message_of(outcome.error));
    }

    return outcome.value;
  }

  /**
   * レコードハッシュの連鎖と明細の正規化順を検証する。
   */
  verify(): void {
    const outcome = this.ledger.verify();

    if (outcome.type === "failure") {
      throw new Error(error_message_of(outcome.error));
    }
  }

  /**
   * 保持する全レコード（記帳順）を返す。
   */
  records(): JournalEntryRecord[] {
    const outcome = this.ledger.records();

    if (outcome.type === "failure") {
      throw new Error(error_message_of(outcome.error));
    }

    return outcome.records;
  }

  /**
   * 総勘定元帳の勘定ページ（勘定科目ID昇順）を返す。
   */
  general_ledger(): AccountLedgerPage[] {
    const outcome = this.ledger.general_ledger();

    if (outcome.type === "failure") {
      throw new Error(error_message_of(outcome.error));
    }

    return outcome.value.pages;
  }

  /**
   * 特定の勘定科目のページを返す。転記がない場合は空のページ。
   */
  account_page(account_id: string): AccountLedgerPage {
    const outcome = this.ledger.account_page(account_id);

    if (outcome.type === "failure") {
      throw new Error(error_message_of(outcome.error));
    }

    return outcome.page;
  }

  /**
   * wasmインスタンスのメモリを解放する。
   *
   * wasm-bindgenのクラスはGCの対象ではないため、使い終わったら明示的に
   * `free()` を呼ぶ。
   */
  free(): void {
    this.ledger.free();
  }
}
