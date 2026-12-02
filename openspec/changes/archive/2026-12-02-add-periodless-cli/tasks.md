# Tasks

## 1. CLIクレートの基盤

- [x] 1.1 `crates/periodless-cli` をworkspaceへ追加し、`periodless-core` と
      `periodless-journal-dsl` への依存を設定して
      `cargo check -p periodless-cli` が成功することを確認する
- [x] 1.2 型付きのグローバル引数、サブコマンド、入力パス、`--help`、`--version`
      を定義し、`cargo run -p periodless-cli -- --help` と
      `cargo run -p periodless-cli -- --version`
      が終了コード0になることを確認する
- [x] 1.3 ファイル入力、`-`
      およびパス省略時の標準入力を共通処理へ接続し、存在しないファイルと不正UTF-8入力が終了コード1・標準エラー出力になる統合テストを追加する

## 2. 仕訳コマンド

- [x] 2.1 `parse`
      サブコマンドを実装し、構文解析に成功した入力の結果と、構文エラーの位置を標準出力／標準エラー出力へ分離して終了コード2を返すテストを追加する
- [x] 2.2 `validate`
      サブコマンドを実装し、既存のDSL検証結果を再利用して検証違反を終了コード2、警告のみを終了コード0で報告するテストを追加する
- [x] 2.3 `print` サブコマンドを実装し、既存の `JournalEntryPrinter`
      で正規化した再解析可能なテキストを標準出力へ出し、構文不正時に部分出力しないテストを追加する

## 3. 利用者向け文書

- [x] 3.1
      READMEまたは開発者向け文書に、ファイル入力・stdin入力・parse・validate・printの実行例と終了コードを追記し、記載コマンドを実際に実行して成功することを確認する
- [x] 3.2
      CLIの公開APIと利用例にrustdocまたは実行可能なdoctestを追加し、`cargo test --doc -p periodless-cli`
      が成功することを確認する

## 4. 統合検証

- [x] 4.1
      CLIの成功・構文エラー・意味検証エラー・警告・読込エラー・stdin入力を統合テストで網羅し、仕様の終了コードとstdout/stderr契約を満たすことを確認する
- [x] 4.2
      `cargo test --workspace --all-targets`、`cargo test --doc`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check`
      を実行し、新しいCLIを含む既存品質ゲートがすべて成功することを確認する
- [x] 4.3
      OpenSpecの変更検証を実行し、`openspec validate add-periodless-cli --type change --strict`
      が成功することを確認する
