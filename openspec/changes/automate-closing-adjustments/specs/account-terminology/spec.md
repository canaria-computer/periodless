# Spec Delta

## MODIFIED Requirements

### Requirement: 会計基本概念のユビキタス言語定義

勘定科目だけでなく、仕訳、伝票、借方、貸方、仕訳帳、損益計算書、貸借対照表、決算整理、取引日時、コミット日時、適用通信欄、台帳、前レコードハッシュ、レコードハッシュ、取引ID（仕丁）、総勘定元帳、附随情報、暦日、割合、台帳のスナップショット、決算リリース、決算、決算の基準などの基本ドメイン概念についても、日本語と英語識別子の標準対訳をドキュメント内で明示しなければならない（SHALL）。

#### Scenario: ドメインモデルの型・API命名

- **WHEN** 複式簿記のドメインモデルや公開APIを設計・実装する場合
- **THEN** 標準対訳で定義された英語ドメイン用語（`JournalEntry`, `Debit`,
  `Credit`, `Slip`, `Account`, `GeneralJournal`, `IncomeStatement`,
  `BalanceSheet`, `TransactionAt`, `CommittedAt`, `Memo`, `Ledger`, `RecordHash`
  等）を一貫して使用する

#### Scenario: 仕訳記録機能の用語の使用

- **WHEN** 仕訳記録機能の型・変数・メソッド・ドキュメントを記述する場合
- **THEN** 取引日時＝`TransactionAt` /
  `transaction_at`、コミット日時＝`CommittedAt` /
  `committed_at`、適用通信欄＝`Memo` / `memo`、台帳＝`Ledger` /
  `ledger`、前レコードハッシュ＝`previous_record_hash`、レコードハッシュ＝`RecordHash`
  / `record_hash` の標準対訳を使用する

#### Scenario: 取引ID（仕丁）の用語の使用

- **WHEN** 総勘定元帳の転記行から元の仕訳を参照する識別子を記述する場合
- **THEN** 取引ID（仕丁）＝レコードハッシュ `RecordHash` / `record_hash`
  の標準対訳を使用する（仕丁は元の仕訳レコードのレコードハッシュをそのまま用いる概念であり、新規の識別子を導入しない）

#### Scenario: 附随情報の用語の使用

- **WHEN**
  仕訳に付与する附随情報、その中の日付・割合を表す型・変数・メソッド、または文書を記述する場合
- **THEN** 附随情報＝`Supplement` / `supplement`、暦日＝`CalendarDate` /
  `calendar_date`、割合＝`Rate` / `rate`、償却の基準＝`FixedAssetBasis` /
  `fixed_asset_basis`、認識の基準＝`AccrualBasis` /
  `accrual_basis`、基準への記帳の参照＝`BasisPosting` /
  `basis_posting`、決算整理の根拠＝`ClosingAdjustmentBasis` /
  `closing_adjustment_basis` の標準対訳を使用する

#### Scenario: 決算整理自動化の用語の使用

- **WHEN**
  決算整理の自動算定や台帳の時点の確定を表す型・変数・メソッド・文書を記述する場合
- **THEN** 台帳のスナップショット＝`LedgerSnapshot` /
  `ledger_snapshot`、決算リリース＝`ClosingRelease` /
  `closing_release`、決算＝`Closing` / `closing`、決算の基準＝`ClosingBasis` /
  `closing_basis`、残高試算表＝`TrialBalance` / `trial_balance`
  の標準対訳を使用する
