# Tasks

## 1. 文法とパーサーの骨格

- [x] 1.1 `general_journal.pest` の失敗するテストを追加し、未実装で Red
      になることを確認する
- [x] 1.2 `general_journal.pest`
      を追加し、取引開始行・明細行・空行・コメントを解析して
      `cargo test -p periodless-journal-dsl` が通る
- [x] 1.3 `GeneralJournalGrammar` と `GeneralJournalSyntaxError` /
      `GeneralJournalSyntaxViolation`
      を追加し、構文エラーが位置情報付きで返るテストが通る

## 2. 日時解決

- [x] 2.1
      日付4形式と時刻3形式を解析するテストを追加し、不正形式が拒否されることを確認する
- [x] 2.2 `DateTimeNotation` / `ResolvedDateTime`
      を追加し、年継承・年月継承・完全省略・時刻零時・月年またぎ・遡及解決のテストが通る
- [x] 2.3 最初の取引で年月日が省略された場合に構文エラーとなるテストが通る

## 3. 解析結果と公開 API

- [x] 3.1 `DatedJournalEntry` と `GeneralJournalDescription`
      を追加し、フルーエント API
      で取引・明細・注記・解決済み日時を取得できるテストが通る
- [x] 3.2 `lib.rs` から新規型を公開し、`cargo test --doc` の doctest が通る
- [x] 3.3 複数取引の順序保持・明細の非集約・複数行コメントの保持テストが通る

## 4. 回帰と検証

- [x] 4.1 既存 `journal_entry.pest` と同じ明細行が `general_journal.pest`
      でも解析される回帰テストが通る
- [x] 4.2
      貸借不一致・同一科目重複・暦不正・単調性違反が構文上受理されるテストが通る
- [ ] 4.3 `cargo test --workspace --all-targets`, `cargo test --doc`,
      `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo fmt --all -- --check`, `deno fmt --check` がすべて成功する

注: 上記のうち Rust の4コマンドはすべて成功。リポジトリ全体の `deno fmt --check`
のみ、ローカルの `core.autocrlf=true` により既存ファイルが CRLF
でチェックアウトされているため失敗する。今回追加した4成果物は個別に
`deno fmt --check` を通過しており、この失敗は本 change の差分に起因しない。
