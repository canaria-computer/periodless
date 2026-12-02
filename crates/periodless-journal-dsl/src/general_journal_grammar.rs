use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "general_journal.pest"]
pub(crate) struct GeneralJournalGrammar;
