//! Windows 標準の音の仕組み（WASAPI）から、音の出入口の情報を取り出す部分。
//! Windows 専用。音を出す・録る・設定を変えることはしない。
#![cfg(windows)]
// 呼び出し側（実行の流れ）は #5 で作る。それまでの暫定で、使われていない警告を止める。
// #5 で main.rs から使い始めたら、この1行を消すこと。
#![allow(dead_code)]

use crate::formats::{Candidate, candidates, channel_masks, choose_open, summarize};
use crate::report::{
    DevicePeriod, Endpoint, Exclusive, ExclusiveOpen, Flow, MixFormat, SharedPeriods,
};

use windows::Win32::Devices::FunctionDiscovery::{
    PKEY_Device_ContainerId, PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName,
    PKEY_DeviceInterface_FriendlyName,
};
use windows::Win32::Foundation::{PROPERTYKEY, S_OK};
use windows::Win32::Media::Audio::{
    AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED, AUDCLNT_SHAREMODE_EXCLUSIVE,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, DEVICE_STATE_ACTIVE, EDataFlow, IAudioClient, IAudioClient3,
    IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX,
    WAVEFORMATEXTENSIBLE, WAVEFORMATEXTENSIBLE_0, eCapture, eRender,
};
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PropVariantClear, PropVariantToGUID, PropVariantToStringAlloc,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{HRESULT, Interface};

/// 拡張形式（WAVEFORMATEXTENSIBLE）で、基本部分のあとに続く追加情報の大きさ。
const EXTENSIBLE_EXTRA_BYTES: u16 = 22;

/// 失敗を「0x8889000A（説明）」の形の文字にする。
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

fn describe_hresult(hr: HRESULT) -> String {
    describe(&windows::core::Error::from(hr))
}

fn flow_label(flow: Flow) -> &'static str {
    match flow {
        Flow::Render => "再生",
        Flow::Capture => "録音",
    }
}

/// 設定の値（PROPVARIANT）を持ち、手放すときに必ず解放する入れ物。
/// この部品のバージョンでは PROPVARIANT が自動で解放されないため。
struct PropValue(PROPVARIANT);

impl Drop for PropValue {
    fn drop(&mut self) {
        // 安全：self.0 は IPropertyStore::GetValue が初期化した値で、ここで1回だけ解放する。
        // 解放の失敗は報告先がなく、値の読み取りはすでに終わっているため、結果は使わない。
        let _ = unsafe { PropVariantClear(&mut self.0) };
    }
}

/// CoTaskMemAlloc で確保された領域を持ち、手放すときに必ず解放する入れ物。
struct CoTaskMem<T>(*mut T);

impl<T> Drop for CoTaskMem<T> {
    fn drop(&mut self) {
        // 安全：self.0 は Windows が CoTaskMemAlloc で確保して渡した領域で、ここで1回だけ解放する。
        // 空の場所を渡しても CoTaskMemFree は何もしない（公式の説明どおり）。
        unsafe { CoTaskMemFree(Some(self.0.cast_const().cast())) };
    }
}

/// 設定の入れ物から値を1つ取り出す。読めなければ None。
fn read_value(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<PropValue> {
    // 安全：store は有効な参照、key は部品の定数への参照。
    unsafe { store.GetValue(key) }.ok().map(PropValue)
}

/// 設定の入れ物から文字の値を読む。読めない・空なら None。
fn read_string(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    let value = read_value(store, key)?;
    // 安全：value.0 は GetValue が初期化した有効な値。
    let text = unsafe { PropVariantToStringAlloc(&value.0) }.ok()?;
    let owned = CoTaskMem(text.0);
    if owned.0.is_null() {
        return None;
    }
    // 安全：text は空でなく、PropVariantToStringAlloc が作った、末尾が0の文字列。
    let s = unsafe { text.to_string() }.ok()?;
    let s = s.trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// 物理機材の識別子（GUID）を文字にして読む。読めなければ None。
fn read_guid(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    let value = read_value(store, key)?;
    // 安全：value.0 は GetValue が初期化した有効な値。
    let guid = unsafe { PropVariantToGUID(&value.0) }.ok()?;
    Some(format!("{guid:?}"))
}

/// 音の形の領域を読み、報告用の形にする。
/// 安全：format は空でなく、少なくとも WAVEFORMATEX の大きさを読める領域を指していること。
unsafe fn parse_format(format: *const WAVEFORMATEX) -> MixFormat {
    // 安全：呼び出し側が保証。構造体は詰めて並ぶ形なので、位置合わせを仮定せずに読む。
    let base = unsafe { format.read_unaligned() };
    let tag = u32::from(base.wFormatTag);
    let float = if tag == WAVE_FORMAT_IEEE_FLOAT {
        true
    } else if tag == WAVE_FORMAT_EXTENSIBLE && base.cbSize >= EXTENSIBLE_EXTRA_BYTES {
        // 安全：cbSize が拡張部分の大きさ以上あるので、拡張形式全体を読める。
        let ext = unsafe { format.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned() };
        let sub = ext.SubFormat;
        sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
    } else {
        false
    };
    MixFormat {
        channels: base.nChannels,
        sample_rate: base.nSamplesPerSec,
        bits: base.wBitsPerSample,
        float,
    }
}

/// 出入口から IAudioClient を取り出し、共有モードの情報を読む。
fn read_audio(
    device: &IMMDevice,
) -> (
    Result<MixFormat, String>,
    Result<DevicePeriod, String>,
    Result<SharedPeriods, String>,
) {
    // 安全：device は有効な参照。引数の追加情報は渡さない。
    let client: IAudioClient = match unsafe { device.Activate(CLSCTX_ALL, None) } {
        Ok(c) => c,
        Err(e) => {
            let reason = format!("音の窓口を開けなかった：{}", describe(&e));
            return (Err(reason.clone()), Err(reason.clone()), Err(reason));
        }
    };

    // 共有時の音の形。領域は CoTaskMem が手放すときに解放する。
    // 安全：client は有効な参照。
    let mix_area = unsafe { client.GetMixFormat() }
        .map_err(|e| describe(&e))
        .and_then(|p| {
            if p.is_null() {
                Err("音の形の領域が空で返ってきた".to_string())
            } else {
                Ok(CoTaskMem(p))
            }
        });
    let mix = match &mix_area {
        // 安全：領域は空でないことを上で確かめた、Windows が返した音の形。
        Ok(area) => Ok(unsafe { parse_format(area.0) }),
        Err(reason) => Err(reason.clone()),
    };

    let mut default_hns: i64 = 0;
    let mut minimum_hns: i64 = 0;
    // 安全：書き込み先はこの関数の変数。
    let device_period =
        unsafe { client.GetDevicePeriod(Some(&mut default_hns), Some(&mut minimum_hns)) }
            .map(|()| DevicePeriod {
                default_ms: default_hns as f64 / 10_000.0,
                minimum_ms: minimum_hns as f64 / 10_000.0,
            })
            .map_err(|e| describe(&e));

    let shared = match &mix_area {
        Err(_) => Err("共有時の音の形が取れなかったため調べられない".to_string()),
        Ok(area) => match client.cast::<IAudioClient3>() {
            Err(e) => Err(format!(
                "この出入口は短い周期の指定に対応していない：{}",
                describe(&e)
            )),
            Ok(client3) => {
                let (mut def, mut fund, mut min, mut max) = (0u32, 0u32, 0u32, 0u32);
                // 安全：area.0 は GetMixFormat が返した有効な音の形。書き込み先はこの関数の変数。
                unsafe {
                    client3
                        .GetSharedModeEnginePeriod(area.0, &mut def, &mut fund, &mut min, &mut max)
                }
                .map(|()| SharedPeriods {
                    default_frames: def,
                    fundamental_frames: fund,
                    min_frames: min,
                    max_frames: max,
                })
                .map_err(|e| describe(&e))
            }
        },
    };

    (mix, device_period, shared)
}

fn read_endpoint(flow: Flow, device: &IMMDevice) -> Endpoint {
    // 安全：device は有効な参照。読み取り専用で開く。
    let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok();
    let text = |key: &PROPERTYKEY| store.as_ref().and_then(|s| read_string(s, key));

    let name = text(&PKEY_Device_FriendlyName).unwrap_or_else(|| "（名前なし）".to_string());
    let interface_name = text(&PKEY_DeviceInterface_FriendlyName);
    let connection = text(&PKEY_Device_EnumeratorName);
    let container = store
        .as_ref()
        .and_then(|s| read_guid(s, &PKEY_Device_ContainerId));

    let (mix, device_period, shared) = read_audio(device);

    Endpoint {
        flow,
        name,
        interface_name,
        connection,
        container,
        mix,
        device_period,
        shared,
        exclusive: Exclusive::Skipped,
    }
}

/// 出入口の本体。`collect_endpoints` が返す一覧と同じ順番で並ぶ。
/// 排他の調査（`probe_exclusive`）で、同じ出入口をもう一度開くために使う。
pub struct Devices(Vec<IMMDevice>);

fn collect_flow(
    enumerator: &IMMDeviceEnumerator,
    flow: Flow,
    data_flow: EDataFlow,
    endpoints: &mut Vec<Endpoint>,
    devices: &mut Vec<IMMDevice>,
    errors: &mut Vec<String>,
) {
    let label = flow_label(flow);
    // 安全：enumerator は有効な参照。使用可能な出入口だけを数える。
    let collection = match unsafe { enumerator.EnumAudioEndpoints(data_flow, DEVICE_STATE_ACTIVE) }
    {
        Ok(c) => c,
        Err(e) => {
            errors.push(format!(
                "{label}側の一覧を取得できませんでした（{}）",
                describe(&e)
            ));
            return;
        }
    };
    // 安全：collection は有効な参照。
    let count = match unsafe { collection.GetCount() } {
        Ok(n) => n,
        Err(e) => {
            errors.push(format!(
                "{label}側の数を取得できませんでした（{}）",
                describe(&e)
            ));
            return;
        }
    };
    for index in 0..count {
        // 安全：index は GetCount が返した数より小さい。
        match unsafe { collection.Item(index) } {
            Ok(device) => {
                endpoints.push(read_endpoint(flow, &device));
                devices.push(device);
            }
            Err(e) => errors.push(format!(
                "{label}側の{}番目の出入口を取得できませんでした（{}）",
                index + 1,
                describe(&e)
            )),
        }
    }
}

/// 再生側と録音側の、使用可能な出入口をすべて調べる。
/// 一覧そのものが取れなかった向きは、理由を errors に入れて続行する。
/// 3つ目の値は出入口の本体で、一覧と同じ順番に並ぶ（排他の調査に渡す）。
pub fn collect_endpoints() -> (Vec<Endpoint>, Vec<String>, Devices) {
    let mut endpoints = Vec::new();
    let mut devices = Vec::new();
    let mut errors = Vec::new();

    // 安全：このプロセスでの最初の初期化。追加の引数は使わない。
    // 単一スレッド用の指定にするのは、IAudioClient を最初に使うのは単一スレッド用の指定のスレッドで
    // 行うべきという公式の注意に従うため（IAudioClient::Initialize の説明の「Remarks」）。
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if hr.is_err() {
        errors.push(format!(
            "Windowsの部品の準備に失敗しました（{}）",
            describe_hresult(hr)
        ));
        return (endpoints, errors, Devices(devices));
    }

    // 安全：公式の部品番号で作る。外側の部品は使わない。
    let enumerator: IMMDeviceEnumerator =
        match unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } {
            Ok(e) => e,
            Err(e) => {
                errors.push(format!(
                    "音の出入口を数える部品を作れませんでした（{}）",
                    describe(&e)
                ));
                return (endpoints, errors, Devices(devices));
            }
        };

    collect_flow(
        &enumerator,
        Flow::Render,
        eRender,
        &mut endpoints,
        &mut devices,
        &mut errors,
    );
    collect_flow(
        &enumerator,
        Flow::Capture,
        eCapture,
        &mut endpoints,
        &mut devices,
        &mut errors,
    );
    (endpoints, errors, Devices(devices))
}

// ---------------------------------------------------------------------------
// 排他モードの調査（#4）
// ---------------------------------------------------------------------------

/// Windows に渡す音の形。2チャンネル以下・16ビットは基本形、それ以外は拡張形式。
enum FormatBuf {
    Plain(WAVEFORMATEX),
    Extensible(WAVEFORMATEXTENSIBLE),
}

impl FormatBuf {
    /// 公式の説明どおり、拡張形式は基本形として扱ってよい（先頭が基本形と同じ並び）。
    fn as_ptr(&self) -> *const WAVEFORMATEX {
        match self {
            FormatBuf::Plain(f) => f,
            FormatBuf::Extensible(f) => (f as *const WAVEFORMATEXTENSIBLE).cast(),
        }
    }
}

/// 試す形式から、Windows に渡す音の形を作る。
/// 拡張形式の項目の入れ方は、公式の WAVEFORMATEXTENSIBLE の説明に従う：
/// 形式の番号は WAVE_FORMAT_EXTENSIBLE、cbSize は 22、wBitsPerSample は入れ物の大きさ、
/// wValidBitsPerSample は有効なビット数、SubFormat は整数なら PCM・小数なら IEEE_FLOAT。
fn build_format(c: &Candidate, mask: u32) -> FormatBuf {
    let block = c.block_align();
    let base = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: c.channels,
        nSamplesPerSec: c.rate,
        nAvgBytesPerSec: c.rate * u32::from(block),
        nBlockAlign: block,
        wBitsPerSample: c.kind.container_bits(),
        cbSize: 0,
    };
    if !c.needs_extensible() {
        return FormatBuf::Plain(base);
    }
    FormatBuf::Extensible(WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
            cbSize: EXTENSIBLE_EXTRA_BYTES,
            ..base
        },
        Samples: WAVEFORMATEXTENSIBLE_0 {
            wValidBitsPerSample: c.kind.valid_bits(),
        },
        dwChannelMask: mask,
        SubFormat: if c.kind.is_float() {
            KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
        } else {
            KSDATAFORMAT_SUBTYPE_PCM
        },
    })
}

/// 出入口から新しい IAudioClient を取り出す。
fn activate(device: &IMMDevice) -> Result<IAudioClient, String> {
    // 安全：device は有効な参照。引数の追加情報は渡さない。
    unsafe { device.Activate(CLSCTX_ALL, None) }
        .map_err(|e| format!("音の窓口を開けなかった：{}", describe(&e)))
}

/// 排他でこの形式を受け付けるかを問い合わせる（開かない）。
/// 受け付けたスピーカー配置の指定を返す。どれも受け付けなければ None。
fn supported_mask(client: &IAudioClient, c: &Candidate) -> Option<u32> {
    let masks = if c.needs_extensible() {
        channel_masks(c.channels)
    } else {
        // 基本形には配置の指定が無い。
        vec![0]
    };
    masks.into_iter().find(|&mask| {
        let format = build_format(c, mask);
        // 安全：format はこの関数の中で生きている値。排他の問い合わせでは近い形式の受け取り先を渡さない。
        let hr =
            unsafe { client.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, format.as_ptr(), None) };
        hr == S_OK
    })
}

/// 排他で実際に開き、置き場の大きさを確かめてすぐ手放す。音は出さない（Start を呼ばない）。
fn try_open(device: &IMMDevice, c: &Candidate, mask: u32) -> Result<ExclusiveOpen, String> {
    let client = activate(device)?;
    let mut minimum_hns: i64 = 0;
    // 安全：書き込み先はこの関数の変数。既定の周期は使わないので受け取らない。
    unsafe { client.GetDevicePeriod(None, Some(&mut minimum_hns)) }
        .map_err(|e| format!("機材の最小周期を取得できなかった：{}", describe(&e)))?;
    let format = build_format(c, mask);

    // 合図で起こす方式の排他では、置き場の長さと周期を同じ値にする決まり（公式の説明）。
    // 安全：format はこの関数の中で生きている値。セッションの指定は渡さない。
    let first = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_EXCLUSIVE,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            minimum_hns,
            minimum_hns,
            format.as_ptr(),
            None,
        )
    };
    match first {
        Ok(()) => finish_open(&client, c, minimum_hns),
        Err(e) if e.code() == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED => {
            // 公式の説明の手順どおり、1回だけやり直す：
            // 1. 区切りに合った大きさ（サンプル数）を GetBufferSize で受け取る
            // 2. 失敗した窓口を手放す
            // 3. 大きさを100ナノ秒単位に直す
            // 4. 新しい窓口を取り出す
            // 5. その大きさを置き場の長さと周期にして、もう一度開く
            // 安全：client は有効な参照。
            let frames = unsafe { client.GetBufferSize() }
                .map_err(|e| format!("区切りに合った大きさを取得できなかった：{}", describe(&e)))?;
            drop(client);
            let aligned_hns =
                ((10_000.0 * 1000.0 / f64::from(c.rate) * f64::from(frames)) + 0.5) as i64;
            let retry = activate(device)?;
            // 安全：format はこの関数の中で生きている値。セッションの指定は渡さない。
            unsafe {
                retry.Initialize(
                    AUDCLNT_SHAREMODE_EXCLUSIVE,
                    AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                    aligned_hns,
                    aligned_hns,
                    format.as_ptr(),
                    None,
                )
            }
            .map_err(|e| format!("{}（区切りに合わせて1回やり直した後）", describe(&e)))?;
            finish_open(&retry, c, aligned_hns)
        }
        Err(e) => Err(describe(&e)),
    }
}

fn finish_open(
    client: &IAudioClient,
    c: &Candidate,
    requested_hns: i64,
) -> Result<ExclusiveOpen, String> {
    // 安全：client は Initialize に成功した有効な参照。
    let buffer_frames = unsafe { client.GetBufferSize() }
        .map_err(|e| format!("開けたが置き場の大きさを取得できなかった：{}", describe(&e)))?;
    Ok(ExclusiveOpen {
        format: c.label(),
        requested_ms: requested_hns as f64 / 10_000.0,
        buffer_frames,
    })
}

fn probe_one(endpoint: &Endpoint, device: &IMMDevice) -> Exclusive {
    let (mix_channels, mix_rate) = match &endpoint.mix {
        Ok(m) => (Some(m.channels), Some(m.sample_rate)),
        Err(_) => (None, None),
    };
    let client = match activate(device) {
        Ok(c) => c,
        Err(reason) => {
            return Exclusive::Tested {
                supported: Vec::new(),
                max_channels: None,
                open: Some(Err(reason)),
            };
        }
    };
    // 受け付けた形式と、そのとき受け付けたスピーカー配置の指定を組で持つ。
    let accepted: Vec<(Candidate, u32)> = candidates(mix_channels, mix_rate)
        .into_iter()
        .filter_map(|c| supported_mask(&client, &c).map(|mask| (c, mask)))
        .collect();
    // 問い合わせに使った窓口は、実際に開く前に手放す。
    drop(client);

    let supported: Vec<Candidate> = accepted.iter().map(|(c, _)| *c).collect();
    let (labels, max_channels) = summarize(&supported);
    let open = choose_open(&supported, mix_rate).and_then(|chosen| {
        accepted
            .iter()
            .find(|(c, _)| *c == chosen)
            .map(|(c, mask)| try_open(device, c, *mask))
    });
    Exclusive::Tested {
        supported: labels,
        max_channels,
        open,
    }
}

/// 排他モードの調査を、渡された出入口の一覧に対して行い、各 `Endpoint.exclusive` を埋める。
/// `devices` は `collect_endpoints` が返したもの（同じ順番）。
pub fn probe_exclusive(endpoints: &mut [Endpoint], devices: &Devices) {
    for (endpoint, device) in endpoints.iter_mut().zip(devices.0.iter()) {
        endpoint.exclusive = probe_one(endpoint, device);
    }
}
