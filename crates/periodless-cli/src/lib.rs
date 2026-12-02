//! 仕訳DSLを検証・整形する `periodless` コマンドの実装。
//!
//! 入力ファイルを省略するか `-` を指定すると標準入力を読み込みます。
//! 例えば、次のコマンドは仕訳の構文と既存DSLの検証規則を確認します。
//!
//! ```text
//! periodless validate journal.txt
//! cat journal.txt | periodless print
//! ```

use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use clap::error::ErrorKind;
use clap::{Args, Parser, Subcommand};
use periodless_journal_dsl::{JournalEntryDescription, JournalEntryPrinter};

/// 仕訳DSLを扱うコマンドライン引数。
#[derive(Debug, Parser)]
#[command(
    name = "periodless",
    version,
    about = "仕訳DSLを解析・検証・正規化するコマンド"
)]
pub struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// 仕訳DSLを構文解析する。
    Parse(InputArguments),
    /// 仕訳DSLの既存検証規則を実行する。
    Validate(InputArguments),
    /// 仕訳DSLを正規化して出力する。
    Print(InputArguments),
}

#[derive(Debug, Args)]
struct InputArguments {
    /// 入力ファイル。省略または `-` の場合は標準入力。
    #[arg(value_name = "FILE")]
    file: Option<PathBuf>,
}

/// CLIの処理を実行し、プロセス終了コードを返す。
pub fn run(
    arguments: impl IntoIterator<Item = OsString>,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let cli = match Cli::try_parse_from(arguments) {
        Ok(cli) => cli,
        Err(error) => {
            let rendered = error.render().to_string();
            match error.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => write_text(stdout, &rendered),
                _ => write_text(stderr, &rendered),
            }
            return match error.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => 0,
                _ => 2,
            };
        }
    };

    let (command, input) = match cli.command {
        Command::Parse(arguments) => (CommandKind::Parse, arguments.file),
        Command::Validate(arguments) => (CommandKind::Validate, arguments.file),
        Command::Print(arguments) => (CommandKind::Print, arguments.file),
    };

    let description = match read_description(input.as_deref(), stdin) {
        Ok(description) => description,
        Err(InputError::Syntax(error)) => {
            write_text(stderr, &format!("構文エラー: {error}\n"));
            return 2;
        }
        Err(error) => {
            write_text(stderr, &format!("入力エラー: {error}\n"));
            return 1;
        }
    };

    match command {
        CommandKind::Parse => {
            let debit_count = description.debits().count();
            let credit_count = description.credits().count();
            write_text(
                stdout,
                &format!("解析に成功しました: 借方{debit_count}件、貸方{credit_count}件\n"),
            );
            0
        }
        CommandKind::Validate => match description.validate() {
            Ok(warnings) => {
                write_text(stdout, "検証に成功しました\n");
                for warning in warnings {
                    write_text(stderr, &format!("警告: {warning}\n"));
                }
                0
            }
            Err(errors) => {
                write_text(stderr, &format!("検証エラー:\n{errors}\n"));
                2
            }
        },
        CommandKind::Print => {
            let printed = JournalEntryPrinter::new().print(&description);
            write_text(stdout, &printed);
            0
        }
    }
}

fn write_text(writer: &mut dyn Write, text: &str) {
    let _ = writer.write_all(text.as_bytes());
}

fn read_description(
    path: Option<&Path>,
    stdin: &mut dyn Read,
) -> Result<JournalEntryDescription, InputError> {
    let bytes = match path {
        None => read_stdin(stdin)?,
        Some(path) if path == Path::new("-") => read_stdin(stdin)?,
        Some(path) => fs::read(path).map_err(|source| InputError::File {
            path: path.to_path_buf(),
            source,
        })?,
    };

    let text = String::from_utf8(bytes).map_err(InputError::Utf8)?;
    JournalEntryDescription::parse(&text).map_err(InputError::Syntax)
}

fn read_stdin(stdin: &mut dyn Read) -> Result<Vec<u8>, InputError> {
    let mut bytes = Vec::new();
    stdin.read_to_end(&mut bytes).map_err(InputError::Stdin)?;
    Ok(bytes)
}

#[derive(Debug)]
enum InputError {
    File { path: PathBuf, source: io::Error },
    Stdin(io::Error),
    Utf8(std::string::FromUtf8Error),
    Syntax(periodless_journal_dsl::SyntaxError),
}

impl std::fmt::Display for InputError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File { path, source } => {
                write!(
                    formatter,
                    "ファイル {} を読み込めません: {source}",
                    path.display()
                )
            }
            Self::Stdin(source) => write!(formatter, "標準入力を読み込めません: {source}"),
            Self::Utf8(source) => write!(formatter, "入力がUTF-8ではありません: {source}"),
            Self::Syntax(source) => write!(formatter, "構文エラー: {source}"),
        }
    }
}

enum CommandKind {
    Parse,
    Validate,
    Print,
}

#[cfg(test)]
#[allow(non_snake_case)]
mod tests {
    use super::run;
    use std::ffi::OsString;
    use std::io::Cursor;

    fn execute(arguments: &[&str], input: &str) -> (i32, String, String) {
        let arguments = arguments.iter().map(OsString::from).collect::<Vec<_>>();
        let mut stdin = Cursor::new(input.as_bytes().to_vec());
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let code = run(arguments, &mut stdin, &mut stdout, &mut stderr);
        (
            code,
            String::from_utf8(stdout).unwrap_or_default(),
            String::from_utf8(stderr).unwrap_or_default(),
        )
    }

    #[test]
    fn 標準入力を解析できる() {
        let (code, stdout, stderr) = execute(&["periodless", "parse"], "現金 100 / 売上 100\n");

        assert_eq!(code, 0);
        assert!(stdout.contains("解析に成功しました"));
        assert!(stderr.is_empty());
    }
}
