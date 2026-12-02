#![allow(non_snake_case)]

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(arguments: &[&str], input: Option<&[u8]>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_periodless"));
    command.args(arguments);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    command.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });

    let mut child = command.spawn().expect("CLIを起動できる");
    if let Some(input) = input {
        child
            .stdin
            .take()
            .expect("標準入力を取得できる")
            .write_all(input)
            .expect("標準入力へ書き込める");
    }

    child.wait_with_output().expect("CLIの結果を取得できる")
}

#[test]
fn ヘルプとバージョンを表示できる() {
    let help = run(&["--help"], None);
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("validate"));

    let version = run(&["--version"], None);
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).contains("periodless 0.1.0"));
}

#[test]
fn 標準入力を解析できる() {
    let output = run(&["parse"], Some("現金 100 / 売上 100\n".as_bytes()));

    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("解析に成功しました"));
    assert!(output.stderr.is_empty());
}

#[test]
fn 構文エラーは位置を標準エラーへ出力する() {
    let output = run(&["parse", "-"], Some("壊れた入力\n".as_bytes()));

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("1行"));
    assert!(output.stdout.is_empty());
}

#[test]
fn 検証違反は終了コード2になる() {
    let output = run(&["validate"], Some("現金 100 /\n".as_bytes()));

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("検証エラー"));
}

#[test]
fn 検証警告は終了コード0で通知される() {
    let output = run(&["validate"], Some("現金1 100 / 売上 100\n".as_bytes()));

    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("検証に成功しました"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("警告"));
}

#[test]
fn 仕訳を正規化して再解析できる() {
    let output = run(&["print"], Some("現金 1.000 / 売上 1000\n".as_bytes()));

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "現金 1,000 / 売上 1,000\n"
    );

    let reparsed = run(&["parse", "-"], Some(&output.stdout));
    assert_eq!(reparsed.status.code(), Some(0));
}

#[test]
fn 存在しないファイルは終了コード1になる() {
    let output = run(&["parse", "does-not-exist.journal"], None);

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("入力エラー"));
}

#[test]
fn 不正なUTF8ファイルは終了コード1になる() {
    let path = std::env::temp_dir().join(format!(
        "periodless-cli-invalid-utf8-{}.journal",
        std::process::id()
    ));
    std::fs::write(&path, [0xff, 0xfe]).expect("一時ファイルを書き込める");

    let output = run(&["parse", path.to_str().expect("一時パスがUTF-8")], None);

    std::fs::remove_file(path).expect("一時ファイルを削除できる");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("UTF-8"));
}
