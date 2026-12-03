use crate::datetime::{DateTimeNotation, ResolvedDateTime};
use crate::description::DescribedDetail;
use crate::general_journal_error::{GeneralJournalSyntaxError, GeneralJournalSyntaxViolation};
use crate::general_journal_grammar::{GeneralJournalGrammar, Rule};
use pest::Parser;
use pest::error::{Error as PestError, LineColLocation};
use pest::iterators::Pair;

/// 仕訳帳記述の構文解析結果。日時付きの取引を入力順に保持する。
///
/// 構文のみを扱い、貸借一致・科目の重複・暦の妥当性・日時の単調性・金額の値域は
/// 後段の意味検証に委ねる。
///
/// # Examples
///
/// ```
/// use periodless_journal_dsl::GeneralJournalDescription;
///
/// let journal = GeneralJournalDescription::parse(
///     "2026-02-01 消耗品費 2,000 / 現金 2,000\n02-02 通信費 1,000 / 現金 1,000\n",
/// )?;
///
/// let 日時: Vec<String> = journal
///     .transactions()
///     .map(|取引| 取引.datetime().to_string())
///     .collect();
///
/// assert_eq!(日時, vec!["2026-02-01 00:00:00", "2026-02-02 00:00:00"]);
/// # Ok::<(), periodless_journal_dsl::GeneralJournalSyntaxError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralJournalDescription {
    transactions: Vec<DatedJournalEntry>,
}

impl GeneralJournalDescription {
    /// 入力全体を一つの仕訳帳として解析する。
    ///
    /// 日時表記で始まる行ごとに取引を開始し、日時表記を持たない行は直前の取引の
    /// 明細として扱う。空行も取引の区切りとして扱う。最初の取引では年・月・日を
    /// 省略できず、二番目以降は直前の取引から単純継承する。時刻は継承せず、
    /// 省略時は零時として解決する。
    ///
    /// # Errors
    ///
    /// 取引開始行・明細行・日時表記が構文を満たさない場合、明細を持たない取引が
    /// 存在する場合、または最初の取引で年月日が省略された場合に
    /// [`GeneralJournalSyntaxError`] を返す。
    pub fn parse(input: &str) -> Result<Self, GeneralJournalSyntaxError> {
        let parsed =
            GeneralJournalGrammar::parse(Rule::general_journal, input).map_err(malformed)?;

        let root = parsed.into_iter().next().ok_or_else(|| {
            GeneralJournalSyntaxError::new(1, 1, GeneralJournalSyntaxViolation::MalformedJournal)
        })?;

        let mut transactions = Vec::new();
        let mut previous: Option<ResolvedDateTime> = None;

        for pair in root.into_inner() {
            if pair.as_rule() == Rule::transaction {
                transactions.push(parse_transaction(pair, &mut previous)?);
            }
        }

        if transactions.is_empty() {
            return Err(GeneralJournalSyntaxError::new(
                1,
                1,
                GeneralJournalSyntaxViolation::MissingDetail,
            ));
        }

        Ok(Self { transactions })
    }

    /// 取引を入力での出現順に返す。
    ///
    /// # Examples
    ///
    /// ```
    /// use periodless_journal_dsl::GeneralJournalDescription;
    ///
    /// let journal = GeneralJournalDescription::parse(
    ///     "2026-02-01 消耗品費 2,000 / 現金 2,000\n2026-02-02 通信費 1,000 / 現金 1,000\n",
    /// )?;
    ///
    /// assert_eq!(journal.transactions().count(), 2);
    /// # Ok::<(), periodless_journal_dsl::GeneralJournalSyntaxError>(())
    /// ```
    pub fn transactions(&self) -> impl Iterator<Item = &DatedJournalEntry> {
        self.transactions.iter()
    }
}

/// 日時付きの取引。解決済み日時、元の日時表記、明細列、行ごとの注記を保持する。
///
/// 同じ行の借方明細と貸方明細に個別の対応関係は持たせない。明細は入力順に保持し、
/// 集約・重複排除を行わない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatedJournalEntry {
    datetime: ResolvedDateTime,
    notation: DateTimeNotation,
    debits: Vec<DescribedDetail>,
    credits: Vec<DescribedDetail>,
    remarks: Vec<LineRemark>,
}

impl DatedJournalEntry {
    /// 省略を解決した取引日時。
    pub fn datetime(&self) -> &ResolvedDateTime {
        &self.datetime
    }

    /// 入力に現れた元の日時表記。
    pub fn notation(&self) -> &DateTimeNotation {
        &self.notation
    }

    /// 借方明細を入力での出現順に返す。
    pub fn debits(&self) -> impl Iterator<Item = &DescribedDetail> {
        self.debits.iter()
    }

    /// 貸方明細を入力での出現順に返す。
    pub fn credits(&self) -> impl Iterator<Item = &DescribedDetail> {
        self.credits.iter()
    }

    /// 明細行ごとの注記を入力での出現順に返す。コメントが無い行は空文字列。
    pub fn remarks(&self) -> impl Iterator<Item = &LineRemark> {
        self.remarks.iter()
    }
}

/// 明細行に付与されたコメント。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineRemark {
    text: String,
}

impl LineRemark {
    fn new(text: String) -> Self {
        Self { text }
    }

    /// `#` と前後の水平空白を除いたコメントの本文。
    pub fn text(&self) -> &str {
        &self.text
    }
}

fn parse_transaction(
    pair: Pair<'_, Rule>,
    previous: &mut Option<ResolvedDateTime>,
) -> Result<DatedJournalEntry, GeneralJournalSyntaxError> {
    let (line, column) = position(&pair);
    let mut children = pair.into_inner();
    let dated_line = children.next().ok_or_else(|| {
        GeneralJournalSyntaxError::new(
            line,
            column,
            GeneralJournalSyntaxViolation::MalformedJournal,
        )
    })?;

    let mut notation = None;
    let mut debits = Vec::new();
    let mut credits = Vec::new();
    let mut remarks = Vec::new();

    parse_dated_line(
        dated_line,
        &mut notation,
        &mut debits,
        &mut credits,
        &mut remarks,
    )?;

    for continuation in children {
        parse_continuation_line(continuation, &mut debits, &mut credits, &mut remarks);
    }

    let notation = notation.ok_or_else(|| {
        GeneralJournalSyntaxError::new(
            line,
            column,
            GeneralJournalSyntaxViolation::MalformedJournal,
        )
    })?;

    if debits.is_empty() && credits.is_empty() {
        return Err(GeneralJournalSyntaxError::new(
            line,
            column,
            GeneralJournalSyntaxViolation::MissingDetail,
        ));
    }

    let datetime = notation.resolve(previous.as_ref())?;
    *previous = Some(datetime.clone());

    Ok(DatedJournalEntry {
        datetime,
        notation,
        debits,
        credits,
        remarks,
    })
}

fn parse_dated_line(
    pair: Pair<'_, Rule>,
    notation: &mut Option<DateTimeNotation>,
    debits: &mut Vec<DescribedDetail>,
    credits: &mut Vec<DescribedDetail>,
    remarks: &mut Vec<LineRemark>,
) -> Result<(), GeneralJournalSyntaxError> {
    let (line, column) = position(&pair);
    let mut children = pair.into_inner();
    let datetime_pair = children.next().ok_or_else(|| {
        GeneralJournalSyntaxError::new(
            line,
            column,
            GeneralJournalSyntaxViolation::MalformedJournal,
        )
    })?;
    let original = datetime_pair.as_str().to_owned();
    let mut datetime_parts = datetime_pair.into_inner();
    let date_pair = datetime_parts.next().ok_or_else(|| {
        GeneralJournalSyntaxError::new(
            line,
            column,
            GeneralJournalSyntaxViolation::MalformedJournal,
        )
    })?;
    let time_text = datetime_parts.next().map(|part| part.as_str());

    *notation = Some(DateTimeNotation::from_parts(
        &original,
        date_pair.as_str(),
        time_text,
        line,
        column,
    )?);

    let mut has_detail = false;
    for child in children {
        match child.as_rule() {
            Rule::detail_line_body => {
                has_detail = true;
                collect_detail_body(child, debits, credits);
            }
            Rule::comment if has_detail => {
                remarks.push(LineRemark::new(extract_comment(child.as_str())))
            }
            _ => {}
        }
    }

    Ok(())
}

fn parse_continuation_line(
    pair: Pair<'_, Rule>,
    debits: &mut Vec<DescribedDetail>,
    credits: &mut Vec<DescribedDetail>,
    remarks: &mut Vec<LineRemark>,
) {
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::detail_line_body => collect_detail_body(child, debits, credits),
            Rule::comment => remarks.push(LineRemark::new(extract_comment(child.as_str()))),
            _ => {}
        }
    }
}

fn collect_detail_body(
    pair: Pair<'_, Rule>,
    debits: &mut Vec<DescribedDetail>,
    credits: &mut Vec<DescribedDetail>,
) {
    match pair.as_rule() {
        Rule::detail_line_body | Rule::both_sides | Rule::debit_only | Rule::credit_only => {
            for child in pair.into_inner() {
                collect_detail_body(child, debits, credits);
            }
        }
        Rule::debit | Rule::credit => {
            let is_debit = pair.as_rule() == Rule::debit;
            if let Some(detail) = described_detail(pair) {
                if is_debit {
                    debits.push(detail);
                } else {
                    credits.push(detail);
                }
            }
        }
        _ => {}
    }
}

fn described_detail(side: Pair<'_, Rule>) -> Option<DescribedDetail> {
    let detail = side.into_inner().next()?;
    let mut parts = detail.into_inner();
    let account_name = parts.next()?.as_str().to_owned();
    let amount_expression = parts.next()?.as_str().to_owned();

    Some(DescribedDetail::new(account_name, amount_expression))
}

fn extract_comment(raw: &str) -> String {
    raw.strip_prefix('#').unwrap_or(raw).trim().to_owned()
}

fn position(pair: &Pair<'_, Rule>) -> (usize, usize) {
    pair.as_span().start_pos().line_col()
}

fn malformed(error: PestError<Rule>) -> GeneralJournalSyntaxError {
    let (line, column) = match error.line_col {
        LineColLocation::Pos(position) => position,
        LineColLocation::Span(start, _) => start,
    };

    GeneralJournalSyntaxError::new(
        line,
        column,
        GeneralJournalSyntaxViolation::MalformedJournal,
    )
}
