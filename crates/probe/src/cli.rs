//! 起動するときの引数の読み取りと、質問への答えの解釈。
//!
//! Windows には一切依存しない。どの環境でも試験できる。
//! 引数を読むための外部の部品は使わず、標準の機能だけで読む。

use std::io::{BufRead, Write};
use std::path::PathBuf;

/// 排他モードを調べるかどうかの指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExclusiveMode {
    /// 指定なし。実行時に質問する
    Ask,
    /// `--exclusive=yes`
    Yes,
    /// `--exclusive=no`
    No,
}

#[derive(Debug, Clone, PartialEq, Eq)]
// 実際に値を使うのは Windows 専用の実行の流れだけ。Linux 向けのビルドでは
// 読む側が無いので、Linux のときだけ警告を止める（formats.rs と同じ考え方）。
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Options {
    pub exclusive: ExclusiveMode,
    /// 最後に Enter を待つか
    pub pause: bool,
    /// 保存先。指定がなければデスクトップ
    pub out: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// 調べる
    Run(Options),
    /// `--version`：バージョンを出して終わる
    Version,
}

/// 使い方の文字。
pub const USAGE: &str = "使い方：solisa-probe [オプション]
  --exclusive=yes   排他モードの確認をする（質問しない）
  --exclusive=no    排他モードの確認をしない（質問しない）
  --no-pause        最後に Enter キーを待たない
  --out <ファイル>  結果の保存先（指定がなければデスクトップ）
  --version         バージョンを出して終わる";

/// 引数（実行ファイルの名前を除いたもの）を読む。間違いがあれば、利用者に見せる理由を返す。
pub fn parse<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut options = Options {
        exclusive: ExclusiveMode::Ask,
        pause: true,
        out: None,
    };
    let mut version = false;

    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--exclusive=yes" => options.exclusive = ExclusiveMode::Yes,
            "--exclusive=no" => options.exclusive = ExclusiveMode::No,
            "--no-pause" => options.pause = false,
            "--version" => version = true,
            "--out" => match args.next() {
                // 次の引数もオプションに見えるときは、ファイル名の書き忘れとみなす
                Some(path) if !path.is_empty() && !path.starts_with("--") => {
                    options.out = Some(PathBuf::from(path));
                }
                _ => return Err("--out にはファイル名が必要です".to_string()),
            },
            "--exclusive" => {
                return Err(
                    "--exclusive は --exclusive=yes か --exclusive=no の形で指定してください"
                        .to_string(),
                );
            }
            other => {
                if let Some(value) = other.strip_prefix("--exclusive=") {
                    return Err(format!(
                        "--exclusive には yes か no を指定してください（指定された値：{value}）"
                    ));
                }
                return Err(format!("知らない引数です：{other}"));
            }
        }
    }

    if version {
        Ok(Command::Version)
    } else {
        Ok(Command::Run(options))
    }
}

/// 「排他モードの確認をしますか？」への答えの読み取り結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// 使うのは ask_exclusive だけ（下の注釈と同じ理由）。
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Answer {
    Yes,
    No,
    /// 決められた答えではない。質問をもう一度出す
    Invalid,
}

/// 入力された1行を読む。空・`y`・`Y` は確認する、`n`・`N` は確認しない。
// 使うのは ask_exclusive だけ（Windows 専用の流れから呼ばれる）。
#[cfg_attr(not(windows), allow(dead_code))]
pub fn interpret_answer(line: &str) -> Answer {
    match line.trim() {
        "" | "y" | "Y" => Answer::Yes,
        "n" | "N" => Answer::No,
        _ => Answer::Invalid,
    }
}

const QUESTION: &str = "排他モードの確認もしますか？
確認の一瞬、その機材で鳴っている他の音が途切れることがあります。
本番中のパソコンでは n を選んでください。
[Enter または y = 確認する / n = 確認しない] > ";

/// 排他を調べるかを質問して、答えを返す。決められた答え以外ならもう一度質問する。
/// 入力が閉じられていた・読めなかった・質問を書けなかったときは、
/// 他の音を途切れさせない側に倒して「確認しない」にする。
// 呼ぶのは Windows 専用の実行の流れだけ。
#[cfg_attr(not(windows), allow(dead_code))]
pub fn ask_exclusive<R: BufRead, W: Write>(input: &mut R, output: &mut W) -> bool {
    loop {
        if write!(output, "{QUESTION}")
            .and_then(|()| output.flush())
            .is_err()
        {
            return false;
        }
        let mut line = String::new();
        match input.read_line(&mut line) {
            Ok(0) | Err(_) => return false,
            Ok(_) => match interpret_answer(&line) {
                Answer::Yes => return true,
                Answer::No => return false,
                Answer::Invalid => {}
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    fn options(args: &[&str]) -> Options {
        match run(args) {
            Ok(Command::Run(o)) => o,
            other => panic!("調べる指定になるはず：{other:?}"),
        }
    }

    #[test]
    fn 引数なしは対話でenter待ちありで保存先の指定なし() {
        let o = options(&[]);
        assert_eq!(o.exclusive, ExclusiveMode::Ask);
        assert!(o.pause);
        assert_eq!(o.out, None);
    }

    #[test]
    fn exclusiveの指定を読む() {
        assert_eq!(options(&["--exclusive=yes"]).exclusive, ExclusiveMode::Yes);
        assert_eq!(options(&["--exclusive=no"]).exclusive, ExclusiveMode::No);
    }

    #[test]
    fn no_pauseとoutを読む() {
        let o = options(&["--no-pause", "--out", "result.txt"]);
        assert!(!o.pause);
        assert_eq!(o.out, Some(PathBuf::from("result.txt")));
        assert_eq!(o.exclusive, ExclusiveMode::Ask);
    }

    #[test]
    fn versionは調べずに終わる指定になる() {
        assert_eq!(run(&["--version"]), Ok(Command::Version));
    }

    #[test]
    fn 間違った引数はエラーになる() {
        let maybe = run(&["--exclusive=maybe"]).expect_err("maybe は受け付けない");
        assert!(maybe.contains("maybe"));
        assert!(run(&["--exclusive"]).is_err());
        assert!(run(&["--exclusive="]).is_err());

        let no_value = run(&["--out"]).expect_err("値なしは受け付けない");
        assert!(no_value.contains("--out"));
        // 値の代わりに別のオプションが来たときも、書き忘れとして扱う
        assert!(run(&["--out", "--no-pause"]).is_err());
        assert!(run(&["--out", ""]).is_err());

        let unknown = run(&["--unknown"]).expect_err("知らない引数は受け付けない");
        assert!(unknown.contains("--unknown"));
        assert!(run(&["extra"]).is_err());
        // 正しい引数が混ざっていても、間違いがあればエラー
        assert!(run(&["--no-pause", "--version", "--bogus"]).is_err());
    }

    #[test]
    fn 質問への答えを解釈する() {
        assert_eq!(interpret_answer(""), Answer::Yes);
        assert_eq!(interpret_answer("\r\n"), Answer::Yes);
        assert_eq!(interpret_answer("y\n"), Answer::Yes);
        assert_eq!(interpret_answer("Y\r\n"), Answer::Yes);
        assert_eq!(interpret_answer("n\n"), Answer::No);
        assert_eq!(interpret_answer(" N \r\n"), Answer::No);
        assert_eq!(interpret_answer("はい\n"), Answer::Invalid);
        assert_eq!(interpret_answer("yes\n"), Answer::Invalid);
        assert_eq!(interpret_answer("x\n"), Answer::Invalid);
    }

    fn ask(input: &str) -> (bool, String) {
        let mut reader = input.as_bytes();
        let mut written = Vec::new();
        let answer = ask_exclusive(&mut reader, &mut written);
        (answer, String::from_utf8(written).expect("質問は文字"))
    }

    #[test]
    fn 質問は決められた答えが来るまで繰り返す() {
        let (answer, shown) = ask("x\nはい\nn\n");
        assert!(!answer);
        assert_eq!(shown.matches("排他モードの確認もしますか？").count(), 3);
        let (answer, _) = ask("\n");
        assert!(answer);
    }

    #[test]
    fn 入力が閉じられていたら確認しない() {
        let (answer, shown) = ask("");
        assert!(!answer);
        assert_eq!(shown.matches("排他モードの確認もしますか？").count(), 1);
        // 答えが来る前に閉じられた場合も同じ
        let (answer, _) = ask("x\n");
        assert!(!answer);
    }
}
