# periodless-wasm TypeScript の使用例

`periodless-wasm` クレートを `wasm-pack` でビルドし、TypeScriptから
仕訳DSLの構文解析・検証・整形と、追記専用台帳・総勘定元帳を扱う例である。

## セットアップ

```sh
# Rust と wasm32 ターゲット
rustup target add wasm32-unknown-unknown

# wasm-pack
cargo install wasm-pack

# 依存のインストールと wasm のビルド（pkg/ と pkg-web/ が生成される）
npm install
npm run build:wasm
```

## テストと型検査

```sh
npm test        # vitest で全ての使用例を検証する
npm run typecheck
```

## 表現規約

バインディングは次の規約に従う。

- **アウトカム**: 関数もメソッドも例外を投げない。返り値は
  `{ type: "success", ... } | { type: "failure", error }` の判別可能な
  ユニオンであり、`default` 節で `never` に代入する網羅チェックが
  使える（`src/errors.ts` を参照）。
- **勘定科目ID**: 64bit整数で、JavaScriptの安全な整数範囲を超えるため、
  正準な十六進表記（`0x` + 16桁の小文字十六進）の文字列で表す。
- **金額**: 1銭単位（0.01円）の整数 `amount_sen`。安全な整数範囲を超える 値は
  `number_out_of_range` として失敗バリアントで報告される。
- **日時**: 入力はRFC3339、出力は正準文字列 `YYYYMMDDTHHMMSS.sssZ`。

## 使い方（Node / バンドラ）

`--target bundler` でビルドした `pkg` は、インポート時に初期化が完了する。

```ts
import { Ledger, parse_description } from "../pkg/periodless_wasm.js";

const ledger = new Ledger();

const outcome = ledger.append({
  transaction_at: "2026-11-13T02:19:00Z",
  committed_at: "2026-11-13T02:20:00Z",
  debits: [{ account_id: "0x1000ffff00010000", amount_sen: 350_000 }],
  credits: [{ account_id: "0x5000000000010000", amount_sen: 350_000 }],
});

if (outcome.type === "success") {
  console.log(outcome.value.record_hash);
} else {
  console.error(outcome.error);
}

ledger.free();
```

wasm-bindgenのクラスはGCの対象ではないため、使い終わったインスタンスは `free()`
で解放する。

## 使い方（ブラウザ）

`--target web` でビルドした `pkg-web` は、非同期の `init()` を呼んでから 使う。

```ts
import init, { Ledger } from "../pkg-web/periodless_wasm.js";

await init();
```

開発サーバーで確認する:

```sh
npm run browser   # vite が index.html を配信する
```

## 構成

| ファイル              | 内容                                                     |
| --------------------- | -------------------------------------------------------- |
| `src/accounts.ts`     | 例で使う勘定科目マスター（`docs/勘定科目一覧` から採用） |
| `src/errors.ts`       | エラーユニオンの網羅チェックとメッセージ組み立て         |
| `src/format.ts`       | 1銭単位の金額の表示整形                                  |
| `src/journal.ts`      | DSLテキスト → 台帳入力の変換パイプライン                 |
| `src/ledger.ts`       | 台帳を扱うアプリケーション層のファサード                 |
| `src/browser-demo.ts` | ブラウザデモ（`index.html` から読み込む）                |
| `tests/*.test.ts`     | 上記全ての動作を検証するテスト                           |
| `pkg/` `pkg-web/`     | `wasm-pack` の生成物（コミットしない）                   |

## CI

`.github/workflows/wasm.yml` が、`wasm-pack build`（bundler と web の両
ターゲット）と例の `npm test` を実行する。依存関係の変更で WASM への
コンパイルが通らなくなった場合、このジョブが失敗してブロックされる。
