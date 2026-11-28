// 紹介ページの文言。英語と日本語で同じ形にそろえる。
// まだ出来ていないことを、出来ているように書かない（すべて「予定」と明記する）。

export const REPO = 'https://github.com/kajisho5/solisa';
export const RELEASE = 'https://github.com/kajisho5/solisa/releases/latest';
export const PROBE_VERSION = '0.1.0';

export type Lang = 'en' | 'ja';

export interface Copy {
  lang: Lang;
  title: string;
  description: string;
  nav: { plan: string; probe: string; scope: string; other: string; otherHref: string };
  status: string;
  h1: [string, string, string];
  sub: string;
  ctaProbe: string;
  ctaDesign: string;
  stack: { apps: [string, string, string]; layer: string; device: string };
  strip: { label: string; value: string; state: 'ok' | 'now' | 'todo' }[];
  planTitle: string;
  planNote: string;
  planned: string;
  plan: { title: string; body: string }[];
  probeTitle: string;
  probeLead: string;
  checksTitle: string;
  checks: string[];
  neverTitle: string;
  never: string[];
  stepsTitle: string;
  steps: string[];
  warn: string;
  readme: string;
  outTitle: string;
  out: string[];
  footName: string;
  footLicense: string;
}

export const en: Copy = {
  lang: 'en',
  title: 'SOLISA — one shared audio layer for Windows',
  description:
    'SOLISA is an open, low-latency audio server and specification for Windows, built on WASAPI. Research stage: the probe is out, the server is not built yet.',
  nav: { plan: 'Plan', probe: 'Probe', scope: 'Not yet', other: '日本語', otherHref: 'ja/' },
  status: `Research stage · probe v${PROBE_VERSION} out · server not built yet`,
  h1: ['One shared layer between ', 'every app', ' and your audio device.'],
  sub: 'SOLISA — Shared Open Layer for Isolated, Synchronized Audio. An open, low-latency audio server and specification for Windows, built on WASAPI, without the ASIO SDK. Apache-2.0.',
  ctaProbe: `Download solisa-probe v${PROBE_VERSION}`,
  ctaDesign: 'Read the design',
  stack: { apps: ['app A', 'app B', 'app C'], layer: 'SOLISA — shared layer', device: 'audio device · WASAPI' },
  strip: [
    { label: 'Probe', value: `v${PROBE_VERSION} available`, state: 'ok' },
    { label: 'Now', value: 'Measuring real devices', state: 'now' },
    { label: 'Server', value: 'Not built yet', state: 'todo' },
  ],
  planTitle: 'What the first version is meant to do.',
  planNote: 'Nothing in this list exists yet. It is the target the probe results will be checked against.',
  planned: 'planned',
  plan: [
    { title: 'Shared, low latency', body: 'Two or more apps play to one device at once. The server adds exactly one period.' },
    { title: 'No shared crashes', body: 'If the server dies, apps keep running and sound returns after it restarts.' },
    { title: 'Per-app buffers', body: 'Each app picks its own block size, unchanged when the period changes.' },
    { title: 'Change without silence', body: 'Unplug a device or change the period without restarting apps.' },
    { title: 'Every dropout logged', body: 'Time, cause, target and the amount lost — for every glitch.' },
  ],
  probeTitle: 'Start with the probe.',
  probeLead:
    'Before writing the server, SOLISA measures how real audio devices look to Windows. The probe is a single program you run once.',
  checksTitle: 'It checks',
  checks: [
    'How many playback and recording endpoints there are, and on which device',
    'Channels, sample rate and sample format of each endpoint',
    'The device period, and the periods shared mode can use',
    'Which formats exclusive mode accepts, and whether it really opens (only if you say yes)',
  ],
  neverTitle: 'It never',
  never: ['Plays or records sound', 'Changes Windows settings', 'Sends results anywhere — they stay in a text file on your PC'],
  stepsTitle: 'Run it',
  steps: [
    'Download solisa-probe.exe from the latest release.',
    'Double-click it and answer the exclusive-mode question.',
    'Open solisa-probe-result-….txt on your desktop and share its contents.',
  ],
  warn: 'The exe is not signed, so Windows may show a warning. Checking exclusive mode can briefly cut other sound on that device — answer “n” on a PC that is on air.',
  readme: 'Full instructions',
  outTitle: 'Not in the first version',
  out: [
    'A settings app',
    'Combining separate devices',
    'Streaming over the network',
    'Mac and Linux',
    'Capturing ordinary apps (a virtual audio device)',
    'An ASIO-compatible interface',
  ],
  footName: 'Shared Open Layer for Isolated, Synchronized Audio',
  footLicense: 'Code: Apache-2.0',
};

export const ja: Copy = {
  lang: 'ja',
  title: 'SOLISA — Windows のための、共有の音声レイヤー',
  description:
    'SOLISA は、Windows で複数のアプリが同時に使える、低遅延の音声サーバーと仕様書を作る公開プロジェクトです。いまは下調べの段階で、本体はまだありません。',
  nav: { plan: '計画', probe: '下調べの道具', scope: 'まだやらないこと', other: 'English', otherHref: '../' },
  status: `下調べの段階 · 道具 v${PROBE_VERSION} 公開中 · 本体は未着手`,
  h1: ['', 'すべてのアプリ', 'と音の機材のあいだに、共有の層を1枚。'],
  sub: 'SOLISA（Shared Open Layer for Isolated, Synchronized Audio）は、Windows で複数のアプリが同時に使える低遅延の音声サーバーと、その仕様書を作る計画です。Windows 標準の WASAPI を使い、ASIO の SDK は使いません。Apache-2.0。',
  ctaProbe: `solisa-probe v${PROBE_VERSION} をダウンロード`,
  ctaDesign: '設計を読む',
  stack: { apps: ['アプリ A', 'アプリ B', 'アプリ C'], layer: 'SOLISA — 共有の層', device: '音の機材 · WASAPI' },
  strip: [
    { label: '下調べの道具', value: `v${PROBE_VERSION} 公開中`, state: 'ok' },
    { label: 'いま', value: '実際の機材を調べている', state: 'now' },
    { label: '音声サーバー', value: 'まだ作っていない', state: 'todo' },
  ],
  planTitle: '最初のバージョンで目指すこと。',
  planNote: 'この一覧はまだ1つも出来ていません。下調べの結果と照らし合わせる目標です。',
  planned: '予定',
  plan: [
    { title: '同時に、低遅延で', body: '2つ以上のアプリが同じ機材へ同時に音を出せる。サーバーで増える遅れは、ちょうど周期1回分。' },
    { title: '落ちても道連れにしない', body: 'サーバーが落ちてもアプリは落ちず、再起動すれば音が戻る。' },
    { title: 'アプリごとのバッファ', body: '1回に受け取るサンプル数をアプリごとに選べる。周期が変わっても変わらない。' },
    { title: '変更で音を止めない', body: '機材の抜き差しや周期の変更で、アプリの再起動が要らない。' },
    { title: '音切れをすべて記録', body: '時刻・原因・対象・欠けた量を、音切れのたびに残す。' },
  ],
  probeTitle: 'まずは下調べから。',
  probeLead: '音声サーバーを書く前に、実際の機材が Windows からどう見えるかを調べます。下調べの道具は、1回実行するだけの小さなプログラムです。',
  checksTitle: '調べること',
  checks: [
    '再生・録音の出入口がいくつあり、どの機材のものか',
    '出入口ごとのチャンネル数、サンプルレート、音の形式',
    '機材の周期と、共有モードで選べる周期',
    '排他モードで受け付ける形式と、実際に開けるか（「確認する」と答えたときだけ）',
  ],
  neverTitle: 'しないこと',
  never: ['音を出す・録る', 'Windows の設定を変える', '結果を外へ送る（結果はパソコンの中の文字ファイルに残るだけ）'],
  stepsTitle: '使い方',
  steps: [
    '最新のリリースから solisa-probe.exe をダウンロードする',
    'ダブルクリックして、排他モードの質問に答える',
    'デスクトップの solisa-probe-result-….txt を開き、中身を共有する',
  ],
  warn: '実行ファイルには署名がないため、Windows が警告を出すことがあります。排他モードを確認すると、その機材の他の音が一瞬途切れることがあります。本番中のパソコンでは「n」を選んでください。',
  readme: '詳しい手順',
  outTitle: '最初のバージョンでは、まだやらないこと',
  out: ['設定画面', '別々の機材の束ね', 'ネットワーク越しの伝送', 'Mac・Linux 対応', '普通のアプリの音の取り込み（仮想の音声デバイス）', 'ASIO 互換の窓口'],
  footName: 'Shared Open Layer for Isolated, Synchronized Audio',
  footLicense: 'コード：Apache-2.0',
};
