mod cli;
mod formats;
mod platform;
mod report;
#[cfg(windows)]
mod wasapi;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args = match std::env::args_os()
        .skip(1)
        .map(|a| {
            a.into_string()
                .map_err(|_| "文字として読めない引数があります".to_string())
        })
        .collect::<Result<Vec<String>, String>>()
    {
        Ok(args) => args,
        Err(reason) => return usage_error(&reason),
    };

    match cli::parse(args) {
        Err(reason) => usage_error(&reason),
        Ok(cli::Command::Version) => {
            println!("solisa-probe {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(cli::Command::Run(options)) => run(options),
    }
}

fn usage_error(reason: &str) -> ExitCode {
    eprintln!("{reason}");
    eprintln!("{}", cli::USAGE);
    ExitCode::from(2)
}

#[cfg(not(windows))]
fn run(_options: cli::Options) -> ExitCode {
    eprintln!("このツールは Windows 専用です");
    ExitCode::from(2)
}

#[cfg(windows)]
fn run(options: cli::Options) -> ExitCode {
    use std::io::{self, BufRead};

    // 1. 画面の文字コードを UTF-8 にする。失敗しても調べは続けるが、理由は見せる。
    if let Err(reason) = platform::set_console_utf8() {
        eprintln!(
            "【注意】画面の文字コードを UTF-8 にできませんでした。日本語が崩れて見えることがあります（{reason}）"
        );
    }

    // 2. 最初の説明
    println!("SOLISA 下調べ：このパソコンの音の出入口を調べます。");
    println!("音は出しません。設定も変えません。結果を外部に送ることもありません。");
    println!();

    // 3. 排他を調べるか
    let check_exclusive = match options.exclusive {
        cli::ExclusiveMode::Yes => true,
        cli::ExclusiveMode::No => false,
        cli::ExclusiveMode::Ask => cli::ask_exclusive(&mut io::stdin().lock(), &mut io::stdout()),
    };

    // 4. 調べる
    println!();
    println!("調べています…");
    let (mut endpoints, enumeration_errors, devices) = wasapi::collect_endpoints();
    if check_exclusive {
        wasapi::probe_exclusive(&mut endpoints, &devices);
    }

    // 5. 報告書を組み立てる
    let now = platform::local_time();
    let report = report::Report {
        tool_version: env!("CARGO_PKG_VERSION").to_string(),
        os_version: platform::os_version(),
        generated_at: platform::format_timestamp(&now),
        endpoints,
        enumeration_errors,
    };
    let text = report::render(&report);

    // 6. 画面に出す
    println!();
    println!("{text}");

    // 7. 保存する
    let saved = platform::save_result(
        &platform::to_file_bytes(&text),
        &platform::result_file_name(&now),
        options.out.as_deref(),
        platform::desktop_dir(),
        platform::exe_dir(),
        &mut |message| eprintln!("【注意】{message}"),
    );
    let code = match saved {
        Ok(saved) => {
            // 8. 保存した場所を知らせる
            println!("結果を保存しました：{}", saved.path.display());
            println!("このファイルの中身をチャットに貼ってください。");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("【失敗】結果を保存できませんでした。{reason}");
            eprintln!(
                "上に表示された結果は画面に残っているので、それを写してチャットに貼ってください。"
            );
            ExitCode::from(1)
        }
    };

    // 9. Enter 待ち。待つだけで値は使わないので、読めなくても何もしない（入力が閉じていれば、そのまま閉じる）。
    if options.pause {
        println!();
        println!("Enterキーで閉じます");
        let _ = io::stdin().lock().read_line(&mut String::new());
    }
    code
}
