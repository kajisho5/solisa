//! 実行の流れで使う小物：画面の文字コード、保存先、現在時刻、Windows のバージョン、ファイルの保存。
//!
//! Windows の機能を呼ぶ関数は `#[cfg(windows)]` で分けてある。
//! 文字の組み立てやファイルの書き出しなど Windows に依存しない部分は、Linux でも試験できるように
//! どの環境でも組み込む。

// Windows の機能を呼ぶ関数と、それを使う実行の流れは Windows のときだけ組み込まれる。
// Linux 向けのビルドでは呼び出し側が無いので、Linux のときだけ警告を止める（formats.rs と同じ考え方）。
#![cfg_attr(not(windows), allow(dead_code))]

use std::path::{Path, PathBuf};

/// 画面の文字コード UTF-8 の番号。
#[cfg(windows)]
const CODE_PAGE_UTF8: u32 = 65001;

/// 現地時刻（年月日と時分秒）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

/// 報告書に入れる日時の文字。例 `2000-01-02 03:04:05`
pub fn format_timestamp(t: &LocalTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

/// 保存するファイルの名前。例 `solisa-probe-result-20000102-030405.txt`
pub fn result_file_name(t: &LocalTime) -> String {
    format!(
        "solisa-probe-result-{:04}{:02}{:02}-{:02}{:02}{:02}.txt",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

/// ファイルに書く中身にする。UTF-8、先頭に BOM、改行は CRLF（メモ帳で崩れないようにするため）。
pub fn to_file_bytes(text: &str) -> Vec<u8> {
    let crlf = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(crlf.as_bytes());
    bytes
}

/// `cmd /c ver` の出力から、空行を除いた1行の文字を取り出す。
/// 文字として読めない・中身が空のときは、理由を返す。
pub fn parse_ver_output(stdout: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(stdout)
        .map_err(|_| "出力を UTF-8 の文字として読めませんでした".to_string())?;
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        Err("出力が空でした".to_string())
    } else {
        Ok(lines.join(" "))
    }
}

/// 保存を試みた結果。
#[derive(Debug, PartialEq, Eq)]
pub struct Saved {
    pub path: PathBuf,
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// 結果を保存する。保存できなかった理由は `notice` で利用者に見せる。
///
/// - `out` の指定があれば、そこだけに書く（失敗したら別の場所には書かず、エラーにする）。
/// - 指定がなければ、デスクトップに書く。場所が取れない・書けないときは、理由を `notice` に出したうえで
///   実行ファイルと同じフォルダに書く。それも失敗したらエラーにする。
pub fn save_result(
    bytes: &[u8],
    file_name: &str,
    out: Option<&Path>,
    desktop: Result<PathBuf, String>,
    exe_dir: Result<PathBuf, String>,
    notice: &mut dyn FnMut(&str),
) -> Result<Saved, String> {
    if let Some(path) = out {
        return write_file(path, bytes)
            .map(|()| Saved {
                path: path.to_path_buf(),
            })
            .map_err(|e| format!("指定された場所に保存できませんでした（{e}）"));
    }

    let desktop_reason = match desktop {
        Ok(dir) => {
            let path = dir.join(file_name);
            match write_file(&path, bytes) {
                Ok(()) => return Ok(Saved { path }),
                Err(e) => format!("デスクトップに保存できませんでした（{e}）"),
            }
        }
        Err(e) => format!("デスクトップの場所を調べられませんでした（{e}）"),
    };
    notice(&format!(
        "{desktop_reason}。実行ファイルと同じフォルダに保存します。"
    ));

    let dir = exe_dir.map_err(|e| {
        format!("{desktop_reason}。実行ファイルのあるフォルダも調べられませんでした（{e}）")
    })?;
    let path = dir.join(file_name);
    match write_file(&path, bytes) {
        Ok(()) => Ok(Saved { path }),
        Err(e) => Err(format!(
            "{desktop_reason}。実行ファイルと同じフォルダにも保存できませんでした（{e}）"
        )),
    }
}

/// 実行ファイルのあるフォルダ。
pub fn exe_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "実行ファイルの場所に親のフォルダがありません".to_string())
}

#[cfg(windows)]
mod windows_api {
    use super::{CODE_PAGE_UTF8, LocalTime, PathBuf};
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;

    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::System::Console::{SetConsoleCP, SetConsoleOutputCP};
    use windows::Win32::System::SystemInformation::GetLocalTime;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    use windows::core::PWSTR;

    /// 失敗を「0x80070005（説明）」の形の文字にする。
    fn describe(error: &windows::core::Error) -> String {
        let code = error.code().0 as u32;
        let message = error.message();
        let message = message.trim();
        if message.is_empty() {
            format!("0x{code:08X}（説明なし）")
        } else {
            format!("0x{code:08X}（{message}）")
        }
    }

    /// 画面の文字コードを UTF-8 にする（入力・出力の両方）。
    /// 両方を試し、失敗した分の理由をすべて返す。
    pub fn set_console_utf8() -> Result<(), String> {
        let mut reasons = Vec::new();
        // 安全：数値を1つ渡すだけの呼び出しで、ポインタは使わない。
        if let Err(e) = unsafe { SetConsoleCP(CODE_PAGE_UTF8) } {
            reasons.push(format!("入力：{}", describe(&e)));
        }
        // 安全：同上。
        if let Err(e) = unsafe { SetConsoleOutputCP(CODE_PAGE_UTF8) } {
            reasons.push(format!("出力：{}", describe(&e)));
        }
        if reasons.is_empty() {
            Ok(())
        } else {
            Err(reasons.join(" / "))
        }
    }

    /// CoTaskMemAlloc で確保された文字列を持ち、手放すときに必ず解放する入れ物。
    struct CoString(PWSTR);

    impl Drop for CoString {
        fn drop(&mut self) {
            // 安全：self.0 は SHGetKnownFolderPath が CoTaskMemAlloc で確保して渡した領域で、
            // ここで1回だけ解放する。空の場所を渡しても CoTaskMemFree は何もしない。
            unsafe { CoTaskMemFree(Some(self.0.0 as *const c_void)) };
        }
    }

    /// デスクトップの場所。OneDrive などで移されていても、Windows に聞いた場所を返す。
    pub fn desktop_dir() -> Result<PathBuf, String> {
        // 安全：FOLDERID_Desktop は有効な識別子への参照。ユーザーの指定（None）は「いまのユーザー」。
        // 成功すると、呼び出し側が解放すべき文字列が返る。
        let raw = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) }
            .map_err(|e| describe(&e))?;
        let owned = CoString(raw);
        if owned.0.is_null() {
            return Err("場所の文字列が空でした".to_string());
        }
        // 安全：owned.0 は終端つきの文字列で、owned が生きている間は有効。ここで中身を複製する。
        let wide = unsafe { owned.0.as_wide() };
        Ok(PathBuf::from(std::ffi::OsString::from_wide(wide)))
    }

    /// パソコンの現地時刻。
    pub fn local_time() -> LocalTime {
        // 安全：引数なしで、現在の時刻を値で返すだけ。
        let t = unsafe { GetLocalTime() };
        LocalTime {
            year: t.wYear,
            month: t.wMonth,
            day: t.wDay,
            hour: t.wHour,
            minute: t.wMinute,
            second: t.wSecond,
        }
    }
}

#[cfg(windows)]
pub use windows_api::{desktop_dir, local_time, set_console_utf8};

/// Windows のバージョンの1行。取れなければ「取得できず（理由）」。
#[cfg(windows)]
pub fn os_version() -> String {
    let result = std::process::Command::new("cmd")
        .args(["/c", "ver"])
        .output()
        .map_err(|e| format!("cmd を起動できませんでした：{e}"))
        .and_then(|output| {
            if output.status.success() {
                parse_ver_output(&output.stdout)
            } else {
                Err(format!("cmd が失敗しました（{}）", output.status))
            }
        });
    match result {
        Ok(line) => line,
        Err(reason) => format!("取得できず（{reason}）"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: LocalTime = LocalTime {
        year: 2000,
        month: 1,
        day: 2,
        hour: 3,
        minute: 4,
        second: 5,
    };

    #[test]
    fn 日時とファイル名の形() {
        assert_eq!(format_timestamp(&T), "2000-01-02 03:04:05");
        assert_eq!(
            result_file_name(&T),
            "solisa-probe-result-20000102-030405.txt"
        );
    }

    #[test]
    fn ファイルの中身はbom付きcrlf() {
        let bytes = to_file_bytes("あ\nい\r\nう");
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
        assert_eq!(&bytes[3..], "あ\r\nい\r\nう".as_bytes());
    }

    #[test]
    fn verの出力から空行を除いた1行を取る() {
        let out = b"\r\nMicrosoft Windows [Version 99.0.0]\r\n\r\n";
        assert_eq!(
            parse_ver_output(out),
            Ok("Microsoft Windows [Version 99.0.0]".to_string())
        );
        assert!(parse_ver_output(b"\r\n\r\n").is_err());
        assert!(parse_ver_output(&[0xFF, 0xFE]).is_err());
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("solisa-probe-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("試験用フォルダ");
        dir
    }

    #[test]
    fn 指定の保存先に書く() {
        let dir = temp_dir("out");
        let target = dir.join("result.txt");
        let mut notes = Vec::new();
        let saved = save_result(
            b"abc",
            "x.txt",
            Some(&target),
            Err("使わない".to_string()),
            Err("使わない".to_string()),
            &mut |m| notes.push(m.to_string()),
        )
        .expect("保存できる");
        assert_eq!(saved.path, target);
        assert_eq!(std::fs::read(&target).expect("読める"), b"abc");
        assert!(notes.is_empty());
        std::fs::remove_dir_all(&dir).expect("後片付け");
    }

    #[test]
    fn 指定の保存先に書けなければ別の場所に逃げずエラー() {
        let dir = temp_dir("outfail");
        let target = dir.join("no-such-dir").join("result.txt");
        let result = save_result(
            b"abc",
            "x.txt",
            Some(&target),
            Ok(dir.clone()),
            Ok(dir.clone()),
            &mut |_| {},
        );
        assert!(result.is_err());
        assert!(!dir.join("x.txt").exists());
        std::fs::remove_dir_all(&dir).expect("後片付け");
    }

    #[test]
    fn デスクトップに書く() {
        let dir = temp_dir("desk");
        let saved = save_result(
            b"abc",
            "x.txt",
            None,
            Ok(dir.clone()),
            Err("x".into()),
            &mut |_| {},
        )
        .expect("保存できる");
        assert_eq!(saved.path, dir.join("x.txt"));
        std::fs::remove_dir_all(&dir).expect("後片付け");
    }

    #[test]
    fn デスクトップが取れなければ理由を出して実行ファイルの隣に書く() {
        let dir = temp_dir("fallback");
        let mut notes = Vec::new();
        let saved = save_result(
            b"abc",
            "x.txt",
            None,
            Err("場所なしの理由".to_string()),
            Ok(dir.clone()),
            &mut |m| notes.push(m.to_string()),
        )
        .expect("保存できる");
        assert_eq!(saved.path, dir.join("x.txt"));
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("場所なしの理由"));
        std::fs::remove_dir_all(&dir).expect("後片付け");
    }

    #[test]
    fn デスクトップに書けなければ理由を出して実行ファイルの隣に書く() {
        let dir = temp_dir("fallback2");
        let missing = dir.join("no-such-dir");
        let mut notes = Vec::new();
        let saved = save_result(
            b"abc",
            "x.txt",
            None,
            Ok(missing),
            Ok(dir.clone()),
            &mut |m| notes.push(m.to_string()),
        )
        .expect("保存できる");
        assert_eq!(saved.path, dir.join("x.txt"));
        assert!(notes[0].contains("デスクトップに保存できませんでした"));
        std::fs::remove_dir_all(&dir).expect("後片付け");
    }

    #[test]
    fn どこにも書けなければ両方の理由つきでエラー() {
        let dir = temp_dir("both");
        let missing = dir.join("no-such-dir");
        let err = save_result(
            b"abc",
            "x.txt",
            None,
            Err("場所なしの理由".to_string()),
            Ok(missing),
            &mut |_| {},
        )
        .expect_err("保存できない");
        assert!(err.contains("場所なしの理由"));
        assert!(err.contains("実行ファイルと同じフォルダにも保存できませんでした"));
        std::fs::remove_dir_all(&dir).expect("後片付け");
    }
}
