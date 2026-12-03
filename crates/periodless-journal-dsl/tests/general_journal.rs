use periodless_journal_dsl::{
    GeneralJournalDescription, GeneralJournalSyntaxViolation, JournalEntryDescription,
};

fn sample_journal() -> &'static str {
    concat!(
        "2026-02-01 10:45:23 消耗品費 2,000 / 現金 2,000 # ボールペン@200×10\n",
        "02-02 11:22:33 仕入 320,000 / 現金 64,000　#　現金による回収\n",
        "                            / 買掛金 256,000 #　掛払い\n",
        "\n",
        "---03 12:44:00 通信費 18,200 / 現金 31,100\n",
        "               水道光熱費 12,900 /\n",
        "---04 給料 1,500,000 / 社会保険料預り金 165,000\n",
        "                                 / 所得税預り金 120,000\n",
        "                                 / 現金 1,215,000\n",
    )
}

#[test]
fn 仕訳帳全体を複数の取引へ分割する() {
    let journal = GeneralJournalDescription::parse(sample_journal()).unwrap();

    assert_eq!(journal.transactions().count(), 4);
}

#[test]
fn 日時と最初の明細が同じ行にある取引を解析する() {
    let journal = GeneralJournalDescription::parse(sample_journal()).unwrap();
    let first = journal.transactions().next().unwrap();

    assert_eq!(first.datetime().to_string(), "2026-02-01 10:45:23");
    assert_eq!(first.notation().original(), "2026-02-01 10:45:23");
    assert_eq!(
        first
            .debits()
            .map(|detail| (detail.account_name(), detail.amount_expression()))
            .collect::<Vec<_>>(),
        vec![("消耗品費", "2,000")]
    );
    assert_eq!(
        first
            .credits()
            .map(|detail| (detail.account_name(), detail.amount_expression()))
            .collect::<Vec<_>>(),
        vec![("現金", "2,000")]
    );
    assert_eq!(
        first
            .remarks()
            .map(|remark| remark.text())
            .collect::<Vec<_>>(),
        vec!["ボールペン@200×10"]
    );
}

#[test]
fn 年を省略した取引は直前の年を継承する() {
    let journal = GeneralJournalDescription::parse(sample_journal()).unwrap();
    let second = journal.transactions().nth(1).unwrap();

    assert_eq!(second.datetime().to_string(), "2026-02-02 11:22:33");
    assert_eq!(
        second
            .remarks()
            .map(|remark| remark.text())
            .collect::<Vec<_>>(),
        vec!["現金による回収", "掛払い"]
    );
}

#[test]
fn 年と月を省略した取引は直前の年月を継承する() {
    let journal = GeneralJournalDescription::parse(sample_journal()).unwrap();
    let third = journal.transactions().nth(2).unwrap();

    assert_eq!(third.datetime().to_string(), "2026-02-03 12:44:00");
}

#[test]
fn 時刻を省略した取引は零時として解決する() {
    let journal = GeneralJournalDescription::parse(sample_journal()).unwrap();
    let fourth = journal.transactions().nth(3).unwrap();

    assert_eq!(fourth.datetime().to_string(), "2026-02-04 00:00:00");
}

#[test]
fn 年月日をすべて省略した取引は直前の日付と指定時刻へ解決する() {
    let input = concat!(
        "2026-02-01 10:45:23 消耗品費 2,000 / 現金 2,000\n",
        "----- 13:00 支払家賃 260,000 / 現金 390,000\n",
        "                   差入保証金 130,000 /\n",
    );
    let journal = GeneralJournalDescription::parse(input).unwrap();
    let second = journal.transactions().nth(1).unwrap();

    assert_eq!(second.datetime().to_string(), "2026-02-01 13:00:00");
}

#[test]
fn 最初の取引で年月日が省略されると拒否される() {
    for invalid in [
        "02-02 消耗品費 2,000 / 現金 2,000\n",
        "---03 消耗品費 2,000 / 現金 2,000\n",
        "----- 消耗品費 2,000 / 現金 2,000\n",
    ] {
        let error = GeneralJournalDescription::parse(invalid).unwrap_err();
        assert_eq!(
            error.violation(),
            GeneralJournalSyntaxViolation::IncompleteFirstDate
        );
    }
}

#[test]
fn 不正な日付表記は拒否される() {
    for invalid in [
        "26-02-01 消耗品費 2,000 / 現金 2,000\n",
        "--03 消耗品費 2,000 / 現金 2,000\n",
        "---- 消耗品費 2,000 / 現金 2,000\n",
        "2026/02/01 消耗品費 2,000 / 現金 2,000\n",
    ] {
        assert!(
            GeneralJournalDescription::parse(invalid).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn 秒を省略した時刻は零秒として解決し元の表記を保持する() {
    let input = "2026-02-01 13:00 消耗品費 2,000 / 現金 2,000\n";
    let journal = GeneralJournalDescription::parse(input).unwrap();
    let entry = journal.transactions().next().unwrap();

    assert_eq!(entry.datetime().to_string(), "2026-02-01 13:00:00");
    assert_eq!(entry.notation().original(), "2026-02-01 13:00");
}

#[test]
fn 小数秒は一桁から九桁まで受理する() {
    for fraction in ["1", "12", "123", "123456789"] {
        let input = format!("2026-02-01 10:45:23.{fraction} 消耗品費 2,000 / 現金 2,000\n");
        let journal = GeneralJournalDescription::parse(&input).unwrap();
        let entry = journal.transactions().next().unwrap();

        assert_eq!(entry.datetime().fraction(), fraction);
    }
}

#[test]
fn 小数秒が十桁の時刻は拒否される() {
    let input = "2026-02-01 10:45:23.1234567890 消耗品費 2,000 / 現金 2,000\n";
    assert!(GeneralJournalDescription::parse(input).is_err());
}

#[test]
fn コメントのみの行は空行として取引を区切る() {
    let input = concat!(
        "2026-02-01 消耗品費 2,000 / 現金 2,000\n",
        "# 仕訳の区切り\n",
        "2026-02-02 通信費 1,000 / 現金 1,000\n",
    );
    let journal = GeneralJournalDescription::parse(input).unwrap();

    assert_eq!(journal.transactions().count(), 2);
}

#[test]
fn 明細を持たない取引は拒否される() {
    let input = "2026-02-01 10:45:23\n";
    let error = GeneralJournalDescription::parse(input).unwrap_err();

    assert_eq!(
        error.violation(),
        GeneralJournalSyntaxViolation::MissingDetail
    );
}

#[test]
fn 取引開始前の明細行は拒否される() {
    let input = "消耗品費 2,000 / 現金 2,000\n";
    assert!(GeneralJournalDescription::parse(input).is_err());
}

#[test]
fn 空行とコメントのみの入力は拒否される() {
    assert!(GeneralJournalDescription::parse("\n# コメント\n\n").is_err());
}

#[test]
fn 月をまたいでも繰り上げない() {
    let input = concat!(
        "2026-01-31 消耗品費 2,000 / 現金 2,000\n",
        "---01 通信費 1,000 / 現金 1,000\n",
    );
    let journal = GeneralJournalDescription::parse(input).unwrap();
    let second = journal.transactions().nth(1).unwrap();

    assert_eq!(second.datetime().to_string(), "2026-01-01 00:00:00");
}

#[test]
fn 年をまたいでも繰り上げない() {
    let input = concat!(
        "2026-12-31 消耗品費 2,000 / 現金 2,000\n",
        "---01 通信費 1,000 / 現金 1,000\n",
    );
    let journal = GeneralJournalDescription::parse(input).unwrap();
    let second = journal.transactions().nth(1).unwrap();

    assert_eq!(second.datetime().to_string(), "2026-12-01 00:00:00");
}

#[test]
fn 省略成分は最後に明示した値へ遡って解決する() {
    let input = concat!(
        "2026-01-31 消耗品費 2,000 / 現金 2,000\n",
        "---01 通信費 1,000 / 現金 1,000\n",
        "----- 水道光熱費 500 / 現金 500\n",
    );
    let journal = GeneralJournalDescription::parse(input).unwrap();
    let third = journal.transactions().nth(2).unwrap();

    assert_eq!(third.datetime().to_string(), "2026-01-01 00:00:00");
}

#[test]
fn 貸借不一致と科目重複は構文上受理する() {
    let input = concat!(
        "2026-02-01 消耗品費 2,000 / 現金 3,000\n",
        "2026-02-02 通信費 1,000 / 現金 1,000\n",
        "           通信費 2,000 /\n",
    );
    let journal = GeneralJournalDescription::parse(input).unwrap();

    assert_eq!(journal.transactions().count(), 2);
}

#[test]
fn 暦として不正な日時と単調性違反は構文上受理する() {
    let input = concat!(
        "2026-13-45 25:99:99 消耗品費 2,000 / 現金 2,000\n",
        "2026-01-01 通信費 1,000 / 現金 1,000\n",
    );
    let journal = GeneralJournalDescription::parse(input).unwrap();

    assert_eq!(journal.transactions().count(), 2);
}

#[test]
fn 既存文法と同じ明細行を解析する() {
    let line = "売買目的  有価証券 1,0;00 / 現金 1,0;00\n";
    let dated = format!("2026-02-01 10:45:23 {line}");

    let existing = JournalEntryDescription::parse(line).unwrap();
    let journal = GeneralJournalDescription::parse(&dated).unwrap();
    let entry = journal.transactions().next().unwrap();

    assert_eq!(
        existing.debits().next().unwrap().account_name(),
        entry.debits().next().unwrap().account_name()
    );
    assert_eq!(
        existing.debits().next().unwrap().amount_expression(),
        entry.debits().next().unwrap().amount_expression()
    );
}

#[test]
fn 構文エラーは位置情報を持つ() {
    let input = "2026-02-01 消耗品費 2,000 円 / 現金 2,000\n";
    let error = GeneralJournalDescription::parse(input).unwrap_err();

    assert_eq!(error.line(), 1);
    assert!(error.column() >= 1);
    assert_eq!(
        error.violation(),
        GeneralJournalSyntaxViolation::MalformedJournal
    );
}
