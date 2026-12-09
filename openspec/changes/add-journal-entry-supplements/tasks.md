# Tasks

## 1. 暦日と割合の値オブジェクト

- [x] 1.1 `crates/periodless-core/src/calendar_date.rs` に
      `CalendarDate`（年・月・日からの構築、正準文字列 `YYYY-MM-DD`
      の解析と出力、前後比較）と `CalendarDateError`
      を実装し、日本語テスト名テスト（`うるう日の受理`・`存在しない日付の拒否`・`暦日の前後関係`・`正準文字列からの構築`・`正準形でない文字列の拒否`）で検証する
- [x] 1.2 `crates/periodless-core/src/rate.rs` に
      `Rate`（分子・分母、約分、`RateError`）を実装し、日本語テスト名テスト（`見積率の保持`・`約分による等価`・`分母ゼロ・負の数の拒否`）で検証する
- [x] 1.3 `lib.rs` から `CalendarDate` と `Rate` を再エクスポートし、両方の型に
      rustdoc と doctest を付けて `cargo test --doc -p periodless-core`
      が通ることを確認する

## 2. 附随情報の型と付与

- [x] 2.1 `crates/periodless-core/src/supplement.rs` に
      `Supplement`（`FixedAssetBasis`・`AccrualBasis`・`BasisPosting`）、`BasisReference`、認識の算定方法（期間均等・利息・固定）を実現し、`JournalEntryBuilder::supplement`
      と `JournalEntry::supplements`
      を追加する。付与順で保持されること、付与しない仕訳の列が空であること、内容の違いが等価性に反映されることを日本語テスト名テスト（`付与順での保持`・`附随情報を付与しない仕訳`・`附随情報の内容の違いは等価性に反映される`）で検証する
- [x] 2.2 `build()`
      に固定資産の償却の基準の検証（資産の借方明細・償却対象外の勘定科目・耐用月数・残存価額と償却済みの額の合計・減価償却累計額との一致）を
      `ValidationError::Supplement`
      として実現し、`期中取得の基準の受理`・`期首残高の基準の受理`・`償却対象外の勘定科目の拒否`・`償却済みの額と減価償却累計額の不一致の拒否`・`残存価額と償却済みの額が取得原価を超える拒否`・`耐用月数ゼロの拒否`・`資産の借方明細を欠く仕訳の拒否`
      の日本語テスト名テストで検証する
- [x] 2.3 `build()`
      に経過勘定項目の認識の基準の検証（経過勘定科目・対応する標準科目と費用・収益の組合せ・算定方法の正の値）を実現し、`期間均等の基準の受理`・`利息の基準の受理`・`固定の基準の受理`・`経過勘定以外の勘定科目の拒否`・`経過勘定になりうる標準科目以外の拒否`・`費用と収益の組合せの誤りの拒否`・`金額・期間・利率が正でない拒否`
      の日本語テスト名テストで検証する
- [x] 2.4 違反をまとめて報告することを
      `複数の違反をまとめて報告`・`附随情報の違反と貸借不一致の同時報告`
      の日本語テスト名テストで検証し、附随情報の公開 API に rustdoc と doctest
      （付与から参照までの一連の流れを示すもの）を付けて
      `cargo test --doc -p periodless-core` が通ることを確認する

## 3. レコードハッシュへの反映

- [x] 3.1 `crates/periodless-core/src/record_hash.rs` の preimage を v2
      にして附随情報の列を含め、`附随情報の内容の違いがハッシュに反映されること`・`附随情報の付与順の違いがハッシュに反映されること`・`附随情報の有無がハッシュに反映されること`・`同一内容から同一ハッシュの決定性`
      の日本語テスト名テストで検証する
- [x] 3.2 `crates/periodless-core/src/ledger.rs`
      のハッシュチェーンの既存テスト（`最初のレコードの前レコードハッシュはジェネシスである`・`二件目以降の前レコードハッシュは直近のレコードハッシュである`・`レコードの内容が改変された場合は検証が失敗する`）と
      `GeneralLedger`
      の転記行の取引IDのテストが、ハッシュ値の変化にかかわらず成功することを
      `cargo test -p periodless-core --all-targets` で確認する

## 4. 基準への記帳の参照の検証

- [x] 4.1 `Ledger::append`
      に基準への記帳の参照の検証（参照先の存在・参照先が基準であること・基準に対応する損益勘定の明細）を
      `LedgerError`
      の新しい変種で実現し、日本語テスト名テスト（`参照先が追記済みの基準である場合の受理`・`台帳にないレコードを参照する場合の拒否`・`基準でない位置を参照する場合の拒否`・`基準に対応する損益勘定を欠く仕訳の拒否`）で検証する
- [x] 4.2 `crates/periodless-wasm/src/error.rs`
      に新しい検証違反と台帳エラーの詰め替えを追加し、`examples/wasm-ts/src/errors.ts`
      の網羅チェックを更新して、`examples/wasm-ts` で
      `npm run build:wasm`・`npm run typecheck`・`npm test` が通ることを確認する

## 5. 用語とドキュメントの更新と統合検証

- [x] 5.1 `CONTRIBUTING.md`
      の基本用語対訳表に附随情報・暦日・割合・償却の基準・認識の基準・基準への記帳の参照を追加し、`docs/勘定科目一覧/費用.md`・`docs/勘定科目一覧/収益.md`
      の備考に、支払家賃・支払保険料・支払利息・給料・受取地代・受取利息が経過勘定の算定対象である旨を追記する
- [x] 5.2 統合検証として
      `cargo test --workspace --all-targets`、`cargo test --doc`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check`、変更した
      Markdown の
      `deno fmt --check`、`openspec validate add-journal-entry-supplements --strict`
      のすべてが成功することを確認する
