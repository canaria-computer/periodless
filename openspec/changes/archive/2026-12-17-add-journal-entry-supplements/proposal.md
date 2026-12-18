# Proposal

## Why

決算整理を自動で算定するには、固定資産の起算日と耐用月数、保険料の対象期間、借入金の利率といった算定の基になる情報を、仕訳とともに不変の履歴へ記録しておく必要がある。`journal-entry-recording`
仕様は「附随情報は仕様が未確定のため本レコードには含めず、将来の変更で追加する」と予約しており、本変更はその附随情報（メタデータレコード）を定義する。

## What Changes

- 仕訳に附随情報（`Supplement`）を付与できるようにする。付与されていない仕訳は空の列を持つ。
- 附随情報の種類を定義する。
  - **固定資産の償却の基準**:
    資産の勘定科目・償却の起算日・耐用月数・残存価額・起算日の時点で償却済みの額。
  - **経過勘定項目の認識の基準**:
    経過勘定科目・対応する費用または収益の勘定科目・認識の算定方法（期間均等・利息・固定）。
  - **基準への記帳の参照**: 既存の基準に対する記帳であることを示す参照。
- 暦日（`CalendarDate`）と割合（`Rate`）を導入する。
- 仕訳ビルダーに附随情報を付与するメソッドを追加し、構築時に基準の内容と明細との整合を検証する。違反は既存の検証違反と同じく、検出したすべてを報告して拒否する。
- 台帳は、基準への記帳の参照を持つ仕訳を追記する際に、参照先と記帳内容を検証する。
- レコードハッシュの preimage に附随情報を含め、接頭辞を
  `periodless.journal-entry.v2` に上げる（**BREAKING**:
  既存の仕訳内容のレコードハッシュ値がすべて変わる。永続化層はないため、影響は導出されるハッシュ値と
  `periodless-wasm` のエラーの詰め替えに限られる）。
- 基本用語対訳表（`CONTRIBUTING.md`）と勘定科目一覧の備考を更新する。
- 決算整理の自動算定そのものは、後続の変更 `automate-closing-adjustments`
  で行う。

## Capabilities

### New Capabilities

- `journal-entry-supplement`:
  附随情報の保持、暦日と割合、固定資産の償却の基準と経過勘定項目の認識の基準の構成・検証、基準への記帳の参照と台帳によるその検証

### Modified Capabilities

- `journal-entry-recording`:
  仕訳レコードの構成要素に附随情報の列を加え、レコードハッシュの preimage
  に附随情報を含める
- `account-terminology`:
  基本ドメイン概念の標準対訳へ附随情報・暦日・割合を追加する

## Impact

- `crates/periodless-core/src/journal_entry.rs`:
  仕訳への附随情報の保持、ビルダーへの付与メソッド、構築時の検証
- `crates/periodless-core/src/supplement.rs`（新規）: 附随情報の型
- `crates/periodless-core/src/calendar_date.rs`（新規）: 暦日
- `crates/periodless-core/src/rate.rs`（新規）: 割合
- `crates/periodless-core/src/validation.rs`: 附随情報の検証違反
- `crates/periodless-core/src/record_hash.rs`: preimage の形式（v2）
- `crates/periodless-core/src/ledger.rs`: 基準への記帳の参照の検証
- `crates/periodless-wasm/src/error.rs`、`examples/wasm-ts/src/errors.ts`:
  新しい検証違反・台帳エラーへの詰め替え（附随情報の入出力は後続の変更）
- `CONTRIBUTING.md`、`docs/勘定科目一覧/費用.md`、`docs/勘定科目一覧/収益.md`
- 関連する既存 capability:
  `journal-entry-recording`（仕訳レコードの構成とハッシュチェーン）、`journal-entry-validation`（検証結果の違反と警告の区分）
