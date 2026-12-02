# Proposal

## Why

Periodless
は現在、仕訳DSLと会計コアをRustライブラリとして提供しており、利用者はRustコードを書かなければ解析・検証・整形を実行できない。ライブラリの不変条件を保ったまま、手元の仕訳ファイルや標準入力を検証できる薄いCLIを追加し、日常の記帳確認とCIでの利用経路を提供する。

## What Changes

- Rustワークスペースに `periodless` CLIクレートを追加する。
- 仕訳DSLをファイルまたは標準入力から読み込む。
- `parse`、`validate`、`print` のMVPサブコマンドを提供する。
- 構文エラー、意味検証エラー、警告を人間が読める標準エラー出力と終了コードで報告する。
- 正規化済み仕訳を標準出力へ出力し、パイプラインで利用できるようにする。
- JSON出力などの機械可読形式を設計上の拡張点として扱うが、MVPでは既存のテキスト形式を優先する。
- CLIは既存の `periodless-core` と `periodless-journal-dsl`
  を利用し、会計ルールを重複実装しない。
- Ledgerへの永続的な記帳、設定ファイル、対話型UIはMVPの対象外とする。

## Capabilities

### New Capabilities

- `command-line-interface`:
  仕訳DSLの入力、解析、検証、正規化出力、終了コードおよびエラー報告を定義する。

### Modified Capabilities

- なし。既存の仕訳DSL、記帳、台帳の要件は変更せず、CLIから既存APIを利用する。

## Impact

- `Cargo.toml` のワークスペースメンバーと依存関係を追加する。
- `crates/periodless-cli/`
  にCLIの引数解析、入力読込、出力、終了コード、統合テストを追加する。
- 既存のcoreおよびjournal-dslの公開APIは原則変更しない。
- CLIの利用方法とCIでの検証例をREADMEまたは開発者向け文書に追加する。
- 新しいバイナリのビルド・テスト・clippy・fmtを既存のRust品質ゲートへ含める。
