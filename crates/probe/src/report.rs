//! 調べた結果を「人が読める報告書の文字」にまとめる部分。
//!
//! Windows には一切依存しない。どの環境でも試験できる。
//! データの形は部品どうしの約束なので、項目の名前と型を変えない。

// 呼び出し側（実行の流れと wasapi.rs）は Windows のときだけ組み込まれるため、
// Linux 向けのビルドでは使われていない扱いになる。Windows 向けでは使われるので、Linux のときだけ警告を止める。
#![cfg_attr(not(windows), allow(dead_code))]

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Flow {
    Render,
    Capture,
}

impl Flow {
    fn label(self) -> &'static str {
        match self {
            Flow::Render => "再生",
            Flow::Capture => "録音",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixFormat {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits: u16,
    pub float: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DevicePeriod {
    pub default_ms: f64,
    pub minimum_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SharedPeriods {
    pub default_frames: u32,
    pub fundamental_frames: u32,
    pub min_frames: u32,
    pub max_frames: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExclusiveOpen {
    pub format: String,
    pub requested_ms: f64,
    pub buffer_frames: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Exclusive {
    /// 利用者が「調べない」を選んだ
    Skipped,
    Tested {
        /// 受け付けた形式。例 "8ch 48000Hz 24bit"
        supported: Vec<String>,
        /// 受け付けた最大のチャンネル数
        max_channels: Option<u16>,
        /// 受け付けた形式が無ければ None
        open: Option<Result<ExclusiveOpen, String>>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Endpoint {
    pub flow: Flow,
    /// 出入口の表示名
    pub name: String,
    /// 機材の名前
    pub interface_name: Option<String>,
    /// つなぎ方（USB など）
    pub connection: Option<String>,
    /// 同じ物理機材なら同じ値になる識別子
    pub container: Option<String>,
    pub mix: Result<MixFormat, String>,
    pub device_period: Result<DevicePeriod, String>,
    pub shared: Result<SharedPeriods, String>,
    pub exclusive: Exclusive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub tool_version: String,
    pub os_version: String,
    pub generated_at: String,
    pub endpoints: Vec<Endpoint>,
    /// 一覧そのものが取れなかった理由
    pub enumeration_errors: Vec<String>,
}

/// 共有の最小周期がこの値（ミリ秒）より短ければ「短い周期を選べる」とみなす。
const LOW_LATENCY_LIMIT_MS: f64 = 9.0;

/// サンプル数をミリ秒にする。レートが0なら0。
fn frames_to_ms(frames: u32, sample_rate: u32) -> f64 {
    if sample_rate == 0 {
        0.0
    } else {
        f64::from(frames) * 1000.0 / f64::from(sample_rate)
    }
}

/// 物理機材ごとにまとめた出入口（出入口は「再生が先、録音が後、同じ向きの中は名前順」）。
struct Machine<'a> {
    endpoints: Vec<&'a Endpoint>,
}

impl Machine<'_> {
    fn count(&self, flow: Flow) -> usize {
        self.endpoints.iter().filter(|e| e.flow == flow).count()
    }

    fn title(&self) -> &str {
        self.endpoints
            .iter()
            .find_map(|e| e.interface_name.as_deref())
            .or_else(|| self.endpoints.first().map(|e| e.name.as_str()))
            .unwrap_or("")
    }
}

/// `container` が同じものを1つの機材にまとめる。`None` はまとめず1つずつ別の機材にする。
/// 機材の並びは、最初に現れた順。
fn group_machines(endpoints: &[Endpoint]) -> Vec<Machine<'_>> {
    let mut groups: Vec<(Option<&str>, Vec<&Endpoint>)> = Vec::new();
    for endpoint in endpoints {
        let key = endpoint.container.as_deref();
        let slot = match key {
            Some(_) => groups.iter_mut().find(|(k, _)| *k == key),
            None => None,
        };
        match slot {
            Some((_, list)) => list.push(endpoint),
            None => groups.push((key, vec![endpoint])),
        }
    }
    groups
        .into_iter()
        .map(|(_, mut list)| {
            list.sort_by(|a, b| a.flow.cmp(&b.flow).then_with(|| a.name.cmp(&b.name)));
            Machine { endpoints: list }
        })
        .collect()
}

fn or_none(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or("情報なし")
}

fn render_endpoint(out: &mut String, number: usize, endpoint: &Endpoint) {
    out.push_str(&format!(
        "  [{}] {}：{}\n",
        number,
        endpoint.flow.label(),
        endpoint.name
    ));
    out.push_str(&format!(
        "      機材の名前  ：{}\n",
        or_none(&endpoint.interface_name)
    ));
    out.push_str(&format!(
        "      つなぎ方   ：{}\n",
        or_none(&endpoint.connection)
    ));

    // 共有時の音の形
    match &endpoint.mix {
        Ok(mix) => out.push_str(&format!(
            "      共有時の音の形：{}チャンネル / {}Hz / {}ビット（{}）\n",
            mix.channels,
            mix.sample_rate,
            mix.bits,
            if mix.float { "小数" } else { "整数" }
        )),
        Err(reason) => out.push_str(&format!("      共有時の音の形：取得できず（{reason}）\n")),
    }

    // 機材の周期
    match &endpoint.device_period {
        Ok(p) => out.push_str(&format!(
            "      機材の周期  ：既定 {:.2}ミリ秒 / 最小 {:.2}ミリ秒\n",
            p.default_ms, p.minimum_ms
        )),
        Err(reason) => out.push_str(&format!("      機材の周期  ：取得できず（{reason}）\n")),
    }

    // 共有で選べる周期と、共有・低遅延の判定
    let rate = endpoint.mix.as_ref().ok().map(|m| m.sample_rate);
    match &endpoint.shared {
        Ok(s) => {
            // 見本どおり、全角のかっこの後ろには空白を入れずに「/」を続ける。
            let frames_text = |frames: u32| match rate {
                Some(r) => format!(
                    "{}サンプル（{:.2}ミリ秒）/ ",
                    frames,
                    frames_to_ms(frames, r)
                ),
                // サンプルレートが取れていないときは、ミリ秒に換算しない
                None => format!("{frames}サンプル / "),
            };
            out.push_str(&format!(
                "      共有で選べる周期：最小 {}既定 {}最大 {} / 刻み {}\n",
                frames_text(s.min_frames),
                frames_text(s.default_frames),
                s.max_frames,
                s.fundamental_frames
            ));
            let verdict = match rate {
                Some(r) if frames_to_ms(s.min_frames, r) < LOW_LATENCY_LIMIT_MS => {
                    "短い周期を選べる".to_string()
                }
                Some(_) => "短い周期は選べない（約10ミリ秒のまま）".to_string(),
                None => {
                    "判定できず（共有時の音の形が取れておらず、ミリ秒に換算できません）".to_string()
                }
            };
            out.push_str(&format!("      共有・低遅延 ：{verdict}\n"));
        }
        Err(reason) => {
            out.push_str(&format!("      共有で選べる周期：取得できず（{reason}）\n"));
            out.push_str("      共有・低遅延 ：判定できず（共有で選べる周期が取れていません）\n");
        }
    }

    // 排他
    match &endpoint.exclusive {
        Exclusive::Skipped => {
            out.push_str("      排他     ：調べていない（実行時に「調べない」を選択）\n");
        }
        Exclusive::Tested {
            supported,
            max_channels,
            open,
        } => {
            if supported.is_empty() {
                out.push_str("      排他     ：試した形式はどれも受け付けなかった\n");
            } else {
                match max_channels {
                    Some(n) => out.push_str(&format!("      排他で使える最大チャンネル数：{n}\n")),
                    None => out.push_str("      排他で使える最大チャンネル数：情報なし\n"),
                }
                out.push_str(&format!(
                    "      排他で受け付けた形式：{}\n",
                    supported.join(" / ")
                ));
            }
            match open {
                Some(Ok(o)) => out.push_str(&format!(
                    "      排他で開く  ：成功（{}、頼んだ周期 {:.2}ミリ秒、実際の置き場 {}サンプル）\n",
                    o.format, o.requested_ms, o.buffer_frames
                )),
                Some(Err(reason)) => {
                    out.push_str(&format!("      排他で開く  ：失敗（{reason}）\n"))
                }
                None if supported.is_empty() => {}
                None => out.push_str("      排他で開く  ：試していない\n"),
            }
        }
    }
}

/// 報告書の文字を作る。
pub fn render(report: &Report) -> String {
    let mut out = String::new();
    out.push_str("SOLISA 下調べの結果\n");
    out.push_str("====================\n");
    out.push_str(&format!("道具のバージョン：{}\n", report.tool_version));
    out.push_str(&format!("調べた日時   ：{}\n", report.generated_at));
    out.push_str(&format!("Windows    ：{}\n", report.os_version));
    out.push('\n');

    if !report.enumeration_errors.is_empty() {
        for reason in &report.enumeration_errors {
            out.push_str(&format!("【注意】{reason}\n"));
        }
        out.push('\n');
    }

    let renders = report
        .endpoints
        .iter()
        .filter(|e| e.flow == Flow::Render)
        .count();
    let captures = report.endpoints.len() - renders;
    out.push_str(&format!(
        "見つかった出入口：再生 {renders}個 / 録音 {captures}個（使用可能なものだけ）\n"
    ));

    if report.endpoints.is_empty() {
        out.push('\n');
        out.push_str("音の出入口が1つも見つかりませんでした。\n");
        out.push_str("次のことを確かめてください。\n");
        out.push_str("  ・音の機材がパソコンにつながっていて、電源が入っているか\n");
        out.push_str("  ・Windows の「サウンド」の設定で、その機材が無効になっていないか\n");
        out.push_str("  ・「Windows Audio」サービスが動いているか\n");
        out.push_str("  ・上に【注意】の行があれば、その理由\n");
    } else {
        let mut number = 0;
        for (index, machine) in group_machines(&report.endpoints).iter().enumerate() {
            out.push('\n');
            out.push_str(&format!("■ 機材{}：{}\n", index + 1, machine.title()));
            let (r, c) = (machine.count(Flow::Render), machine.count(Flow::Capture));
            out.push_str(&format!("  この機材の出入口：再生 {r}個 / 録音 {c}個\n"));
            if r >= 2 || c >= 2 {
                out.push_str(
                    "  → 同じ向きの出入口が複数に分かれて見えています（設計判断の材料）\n",
                );
            }
            for endpoint in &machine.endpoints {
                number += 1;
                render_endpoint(&mut out, number, endpoint);
            }
        }
    }

    out.push('\n');
    out.push_str("--------------------\n");
    out.push_str(
        "この結果には、パソコンの名前やユーザー名は入っていません。機材の名前は入っています。\n",
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(flow: Flow, name: &str, container: Option<&str>) -> Endpoint {
        Endpoint {
            flow,
            name: name.to_string(),
            interface_name: Some("架空インターフェース XR-8".to_string()),
            connection: Some("USB".to_string()),
            container: container.map(str::to_string),
            mix: Ok(MixFormat {
                channels: 2,
                sample_rate: 48000,
                bits: 32,
                float: true,
            }),
            device_period: Ok(DevicePeriod {
                default_ms: 10.0,
                minimum_ms: 3.0,
            }),
            shared: Ok(SharedPeriods {
                default_frames: 480,
                fundamental_frames: 16,
                min_frames: 128,
                max_frames: 480,
            }),
            exclusive: Exclusive::Tested {
                supported: vec![
                    "8ch 48000Hz 24bit".to_string(),
                    "2ch 48000Hz 16bit".to_string(),
                ],
                max_channels: Some(8),
                open: Some(Ok(ExclusiveOpen {
                    format: "8ch 48000Hz 24bit".to_string(),
                    requested_ms: 3.0,
                    buffer_frames: 144,
                })),
            },
        }
    }

    fn report(endpoints: Vec<Endpoint>) -> Report {
        Report {
            tool_version: "0.1.0".to_string(),
            os_version: "架空のWindows 99".to_string(),
            generated_at: "2000-01-01 00:00:00".to_string(),
            endpoints,
            enumeration_errors: Vec::new(),
        }
    }

    #[test]
    fn 出入口が0個のとき確認事項を出す() {
        let text = render(&report(Vec::new()));
        assert!(text.contains("再生 0個 / 録音 0個"));
        assert!(text.contains("音の出入口が1つも見つかりませんでした"));
        assert!(!text.contains("■ 機材"));
    }

    #[test]
    fn containerが同じ3個は1つの機材にまとまる() {
        let text = render(&report(vec![
            ep(Flow::Capture, "入力 1-2", Some("c1")),
            ep(Flow::Render, "出力 3-4", Some("c1")),
            ep(Flow::Render, "出力 1-2", Some("c1")),
        ]));
        assert!(text.contains("■ 機材1：架空インターフェース XR-8"));
        assert!(!text.contains("■ 機材2"));
        assert!(text.contains("この機材の出入口：再生 2個 / 録音 1個"));
        assert!(text.contains("複数に分かれて見えています"));
        // 再生が先、同じ向きの中は名前順、通し番号は連番
        let first = text.find("[1] 再生：出力 1-2").expect("1番目");
        let second = text.find("[2] 再生：出力 3-4").expect("2番目");
        let third = text.find("[3] 録音：入力 1-2").expect("3番目");
        assert!(first < second && second < third);
    }

    #[test]
    fn containerが無い2個はまとまらない() {
        let text = render(&report(vec![
            ep(Flow::Render, "出力 1-2", None),
            ep(Flow::Render, "出力 3-4", None),
        ]));
        assert!(text.contains("■ 機材1："));
        assert!(text.contains("■ 機材2："));
        assert!(!text.contains("複数に分かれて"));
    }

    #[test]
    fn 共有の最小周期で低遅延の判定が変わる() {
        let short = render(&report(vec![ep(Flow::Render, "出力 1-2", Some("c1"))]));
        assert!(short.contains("共有・低遅延 ：短い周期を選べる"));
        assert!(short.contains(
            "最小 128サンプル（2.67ミリ秒）/ 既定 480サンプル（10.00ミリ秒）/ 最大 480 / 刻み 16"
        ));

        let mut long = ep(Flow::Render, "出力 1-2", Some("c1"));
        long.shared = Ok(SharedPeriods {
            default_frames: 480,
            fundamental_frames: 480,
            min_frames: 480,
            max_frames: 480,
        });
        let text = render(&report(vec![long]));
        assert!(text.contains("短い周期は選べない"));
        assert!(!text.contains("短い周期を選べる"));
    }

    #[test]
    fn 取れなかった項目は理由つきで出る() {
        let mut e = ep(Flow::Render, "出力 1-2", Some("c1"));
        e.mix = Err("形式の取得に失敗した理由A".to_string());
        e.device_period = Err("周期の取得に失敗した理由B".to_string());
        e.shared = Err("共有周期の取得に失敗した理由C".to_string());
        e.exclusive = Exclusive::Tested {
            supported: vec!["2ch 48000Hz 16bit".to_string()],
            max_channels: Some(2),
            open: Some(Err("排他で開けなかった理由D".to_string())),
        };
        let text = render(&report(vec![e]));
        assert!(text.contains("共有時の音の形：取得できず（形式の取得に失敗した理由A）"));
        assert!(text.contains("機材の周期  ：取得できず（周期の取得に失敗した理由B）"));
        assert!(text.contains("共有で選べる周期：取得できず（共有周期の取得に失敗した理由C）"));
        assert!(text.contains("排他で開く  ：失敗（排他で開けなかった理由D）"));
    }

    #[test]
    fn 一覧の取得失敗は注意つきで出る() {
        let mut r = report(Vec::new());
        r.enumeration_errors = vec![
            "再生側の一覧が取れなかった理由E".to_string(),
            "録音側の一覧が取れなかった理由F".to_string(),
        ];
        let text = render(&r);
        assert!(text.contains("【注意】再生側の一覧が取れなかった理由E"));
        assert!(text.contains("【注意】録音側の一覧が取れなかった理由F"));
    }

    #[test]
    fn 出力にパソコン名やユーザー名の項目を含まない() {
        let text = render(&report(vec![
            ep(Flow::Render, "出力 1-2", Some("c1")),
            ep(Flow::Capture, "入力 1-2", Some("c1")),
        ]));
        assert!(!text.contains("COMPUTERNAME"));
        assert!(!text.contains("USERNAME"));
    }
}
