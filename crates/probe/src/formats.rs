//! 排他モードで試す「音の形式」の組み合わせと、その結果の整理。
//! Windows に依存しないので、どの環境でも試験できる。
// 呼び出し側（wasapi.rs）は Windows のときだけ組み込まれるため、Linux 向けのビルドでは使われていない扱いになる。
// Windows 向けでは使われるので、Linux のときだけ警告を止める。
#![cfg_attr(not(windows), allow(dead_code))]

/// 1サンプルの形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleKind {
    /// 16ビット整数
    Int16,
    /// 24ビット整数（3バイト詰め）
    Int24,
    /// 32ビットの入れ物に有効24ビット
    Int24In32,
    /// 32ビット整数
    Int32,
    /// 32ビット小数
    Float32,
}

impl SampleKind {
    /// 試す順番。
    pub const ALL: [SampleKind; 5] = [
        SampleKind::Int16,
        SampleKind::Int24,
        SampleKind::Int24In32,
        SampleKind::Int32,
        SampleKind::Float32,
    ];

    /// 1サンプルの入れ物の大きさ（ビット）。
    pub fn container_bits(self) -> u16 {
        match self {
            SampleKind::Int16 => 16,
            SampleKind::Int24 => 24,
            SampleKind::Int24In32 | SampleKind::Int32 | SampleKind::Float32 => 32,
        }
    }

    /// 有効なビット数。
    pub fn valid_bits(self) -> u16 {
        match self {
            SampleKind::Int16 => 16,
            SampleKind::Int24 | SampleKind::Int24In32 => 24,
            SampleKind::Int32 | SampleKind::Float32 => 32,
        }
    }

    pub fn is_float(self) -> bool {
        self == SampleKind::Float32
    }

    pub fn label(self) -> &'static str {
        match self {
            SampleKind::Int16 => "16bit",
            SampleKind::Int24 => "24bit",
            SampleKind::Int24In32 => "24bit(32bit枠)",
            SampleKind::Int32 => "32bit",
            SampleKind::Float32 => "32bit小数",
        }
    }

    /// 排他で開くときの優先順位（小さいほど先）。
    /// イシューの決まり：24ビット → 32ビット整数 → 32ビット小数 → 16ビット。
    fn open_preference(self) -> u8 {
        match self {
            SampleKind::Int24 => 0,
            SampleKind::Int24In32 => 1,
            SampleKind::Int32 => 2,
            SampleKind::Float32 => 3,
            SampleKind::Int16 => 4,
        }
    }
}

/// 試す形式1つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub channels: u16,
    pub rate: u32,
    pub kind: SampleKind,
}

impl Candidate {
    /// 報告書に出す書き方（例：`8ch 48000Hz 24bit`）。
    pub fn label(&self) -> String {
        format!("{}ch {}Hz {}", self.channels, self.rate, self.kind.label())
    }

    /// 拡張形式（WAVEFORMATEXTENSIBLE）で渡す必要があるか。
    /// 2チャンネルを超える、または16ビットを超える形式は拡張形式にする。
    pub fn needs_extensible(&self) -> bool {
        self.channels > 2 || self.kind.container_bits() > 16 || self.kind.is_float()
    }

    /// 1フレーム（全チャンネルぶん）の大きさ（バイト）。
    pub fn block_align(&self) -> u16 {
        self.channels * (self.kind.container_bits() / 8)
    }
}

/// 試すチャンネル数（共有時のチャンネル数を先頭に、重複は除く）。
const CHANNELS: [u16; 12] = [1, 2, 4, 6, 8, 10, 12, 16, 18, 20, 24, 32];
/// 試すサンプルレート（共有時のレートを先頭に、重複は除く）。
const RATES: [u32; 2] = [44_100, 48_000];
/// 報告書に載せる形式の上限。
pub const LIST_LIMIT: usize = 12;

fn push_unique<T: PartialEq + Copy>(list: &mut Vec<T>, value: T) {
    if !list.contains(&value) {
        list.push(value);
    }
}

/// 試す組み合わせの一覧を作る。
pub fn candidates(mix_channels: Option<u16>, mix_rate: Option<u32>) -> Vec<Candidate> {
    let mut channels = Vec::new();
    if let Some(c) = mix_channels.filter(|c| *c > 0) {
        channels.push(c);
    }
    for c in CHANNELS {
        push_unique(&mut channels, c);
    }
    let mut rates = Vec::new();
    if let Some(r) = mix_rate.filter(|r| *r > 0) {
        rates.push(r);
    }
    for r in RATES {
        push_unique(&mut rates, r);
    }
    let mut out = Vec::new();
    for &c in &channels {
        for &r in &rates {
            for kind in SampleKind::ALL {
                out.push(Candidate {
                    channels: c,
                    rate: r,
                    kind,
                });
            }
        }
    }
    out
}

/// 拡張形式で試すスピーカー配置の候補（上から順に試す）。
/// 値は公式の説明（WAVEFORMATEXTENSIBLE の dwChannelMask）の各ビットの組み合わせ。
/// 1. よく使われる配置（1・2・4・6・8チャンネルのとき）
/// 2. 下から順にチャンネル数ぶんのビット（18チャンネルまで。ビットの数をチャンネル数と合わせる決まりのため）
/// 3. 0（配置を決めない。スピーカーではなく機材の出入口に直接対応させる指定）
pub fn channel_masks(channels: u16) -> Vec<u32> {
    // 前左 0x1、前右 0x2、前中央 0x4、低音 0x8、後左 0x10、後右 0x20、横左 0x200、横右 0x400
    let layout = match channels {
        1 => Some(0x4),
        2 => Some(0x3),
        4 => Some(0x33),
        6 => Some(0x3F),
        8 => Some(0x63F),
        _ => None,
    };
    let mut masks = Vec::new();
    if let Some(m) = layout {
        masks.push(m);
    }
    if channels > 0 && channels <= 18 {
        push_unique(&mut masks, (1u32 << channels) - 1);
    }
    push_unique(&mut masks, 0);
    masks
}

/// 受け付けた形式を報告書用に整理する。
/// チャンネル数の多い順に並べ、先頭12件まで。13件以上あれば最後に「ほか N件」を足す。
/// 2つ目の値は、受け付けた形式の中で最大のチャンネル数。
pub fn summarize(supported: &[Candidate]) -> (Vec<String>, Option<u16>) {
    let max_channels = supported.iter().map(|c| c.channels).max();
    let mut sorted: Vec<&Candidate> = supported.iter().collect();
    // 並べ替えは安定（同じチャンネル数なら試した順を保つ）。
    sorted.sort_by_key(|c| std::cmp::Reverse(c.channels));
    let mut labels: Vec<String> = sorted.iter().take(LIST_LIMIT).map(|c| c.label()).collect();
    if sorted.len() > LIST_LIMIT {
        labels.push(format!("ほか {}件", sorted.len() - LIST_LIMIT));
    }
    (labels, max_channels)
}

/// 排他で実際に開いてみる形式を1つ選ぶ。
/// 共有時のレートで、チャンネル数が最大のもの。同点なら 24ビット → 32ビット整数 → 32ビット小数 → 16ビット。
/// 共有時のレートで受け付けた形式が無ければ、受け付けた形式の先頭。
pub fn choose_open(supported: &[Candidate], mix_rate: Option<u32>) -> Option<Candidate> {
    let at_mix_rate = supported
        .iter()
        .filter(|c| Some(c.rate) == mix_rate)
        .min_by(|a, b| {
            b.channels
                .cmp(&a.channels)
                .then(a.kind.open_preference().cmp(&b.kind.open_preference()))
        })
        .copied();
    at_mix_rate.or_else(|| supported.first().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(channels: u16, rate: u32, kind: SampleKind) -> Candidate {
        Candidate {
            channels,
            rate,
            kind,
        }
    }

    #[test]
    fn labels_follow_the_agreed_wording() {
        assert_eq!(c(8, 48_000, SampleKind::Int24).label(), "8ch 48000Hz 24bit");
        assert_eq!(
            c(2, 44_100, SampleKind::Float32).label(),
            "2ch 44100Hz 32bit小数"
        );
        assert_eq!(
            c(2, 48_000, SampleKind::Int24In32).label(),
            "2ch 48000Hz 24bit(32bit枠)"
        );
    }

    #[test]
    fn candidates_put_mix_values_first_without_duplicates() {
        let list = candidates(Some(8), Some(48_000));
        let channels: Vec<u16> = list.iter().map(|x| x.channels).collect();
        assert_eq!(channels.first(), Some(&8));
        // 8 は先頭に来て、後ろの一覧からは除かれる → チャンネルは12種類
        let mut unique = channels.clone();
        unique.dedup();
        assert_eq!(unique.len(), 12);
        let rates: Vec<u32> = list.iter().take(5 * 2).map(|x| x.rate).collect();
        assert_eq!(rates.first(), Some(&48_000));
        // 12チャンネル × 2レート × 5種類
        assert_eq!(list.len(), 12 * 2 * 5);
    }

    #[test]
    fn candidates_add_an_unusual_mix_rate_and_channel_count() {
        let list = candidates(Some(3), Some(96_000));
        assert_eq!(list.len(), 13 * 3 * 5);
        assert_eq!(list[0], c(3, 96_000, SampleKind::Int16));
    }

    #[test]
    fn candidates_ignore_missing_mix_values() {
        assert_eq!(candidates(None, None).len(), 12 * 2 * 5);
    }

    #[test]
    fn extensible_is_used_beyond_two_channels_or_sixteen_bits() {
        assert!(!c(2, 48_000, SampleKind::Int16).needs_extensible());
        assert!(c(4, 48_000, SampleKind::Int16).needs_extensible());
        assert!(c(2, 48_000, SampleKind::Int24).needs_extensible());
        assert!(c(1, 48_000, SampleKind::Float32).needs_extensible());
        assert_eq!(c(8, 48_000, SampleKind::Int24).block_align(), 24);
        assert_eq!(c(2, 48_000, SampleKind::Int24In32).block_align(), 8);
    }

    #[test]
    fn channel_masks_match_the_channel_count() {
        assert_eq!(channel_masks(2), vec![0x3, 0]);
        assert_eq!(channel_masks(8), vec![0x63F, 0xFF, 0]);
        assert_eq!(channel_masks(10), vec![0x3FF, 0]);
        assert_eq!(channel_masks(24), vec![0]);
        for n in [1u16, 2, 4, 6, 8, 10, 12, 16, 18] {
            for m in channel_masks(n) {
                assert!(m == 0 || m.count_ones() == u32::from(n), "{n}ch: {m:#x}");
            }
        }
    }

    #[test]
    fn summarize_sorts_by_channels_and_truncates() {
        let mut supported = Vec::new();
        for ch in [2u16, 8, 4] {
            for kind in SampleKind::ALL {
                supported.push(c(ch, 48_000, kind));
            }
        }
        let (labels, max) = summarize(&supported);
        assert_eq!(max, Some(8));
        assert_eq!(labels.len(), LIST_LIMIT + 1);
        assert!(labels[0].starts_with("8ch"));
        assert!(labels[5].starts_with("4ch"));
        assert_eq!(labels[LIST_LIMIT], "ほか 3件");
    }

    #[test]
    fn summarize_of_nothing_is_empty() {
        assert_eq!(summarize(&[]), (Vec::new(), None));
    }

    #[test]
    fn summarize_without_overflow_has_no_tail() {
        let supported = vec![
            c(2, 48_000, SampleKind::Int16),
            c(2, 48_000, SampleKind::Int24),
        ];
        let (labels, _) = summarize(&supported);
        assert_eq!(labels, vec!["2ch 48000Hz 16bit", "2ch 48000Hz 24bit"]);
    }

    #[test]
    fn choose_open_prefers_mix_rate_most_channels_then_24bit() {
        let supported = vec![
            c(2, 48_000, SampleKind::Int24),
            c(8, 44_100, SampleKind::Int24),
            c(8, 48_000, SampleKind::Int16),
            c(8, 48_000, SampleKind::Float32),
            c(8, 48_000, SampleKind::Int32),
        ];
        assert_eq!(
            choose_open(&supported, Some(48_000)),
            Some(c(8, 48_000, SampleKind::Int32))
        );
    }

    #[test]
    fn choose_open_falls_back_to_the_first_supported() {
        let supported = vec![
            c(2, 44_100, SampleKind::Int16),
            c(8, 44_100, SampleKind::Int24),
        ];
        assert_eq!(
            choose_open(&supported, Some(48_000)),
            Some(c(2, 44_100, SampleKind::Int16))
        );
        assert_eq!(choose_open(&[], Some(48_000)), None);
    }
}
