# SOLISA

紹介ページ（英語・日本語）：https://kajisho5.github.io/solisa/

SOLISA（Shared Open Layer for Isolated, Synchronized Audio）は、Windows で動く、複数のアプリが同時に使える低遅延の音声サーバーと、その取り決めを書いた仕様書を作る計画です。

**いまは下調べの段階で、音声サーバー本体はまだ作り始めていません。** 先に、お使いのパソコンと音の機材が Windows からどう見えるかを調べる小さな道具 `solisa-probe` を用意しました。設計の背景は [docs/DESIGN.md](docs/DESIGN.md)、作業の計画は [docs/PLAN.md](docs/PLAN.md) をご覧ください。

## 下調べの道具 `solisa-probe` でわかること

- 音の出入口（再生・録音）がいくつあるか、どの機材のものか
- 出入口ごとのチャンネル数、サンプルレート、音の形式
- 機材の周期と、Windows の共有モードで選べる周期（短い周期を選べるか）
- 排他モードで受け付ける形式と、実際に排他モードで開けるか（質問に「確認する」と答えたときだけ）

## やらないこと

- 音を出す、音を録る
- Windows の設定を変える
- 結果を外部へ送る（結果はパソコンの中の文字ファイルに保存されるだけです）

## 実行のしかた

Windows のパソコンで1回だけ実行します。

1. リリースのページ <https://github.com/kajisho5/solisa/releases/latest> を開きます。
2. `solisa-probe.exe` をダウンロードします。
3. ダウンロードした `solisa-probe.exe` をダブルクリックします。
4. Windows の警告が出たときは、次のように進みます。
   - この実行ファイルには署名がありません。そのため Windows が警告を出すことがあり、発行元は「不明」と表示されます。
   - Microsoft の資料には、署名のない実行ファイルでは「Windows protected your PC」という警告が出て、「More info」を選んだあと「Run anyway」を選ぶと実行できる、と書かれています（英語の表示の場合）。日本語の表示でのボタン名は確認できていません。
   - 資料：<https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation> 、<https://learn.microsoft.com/windows/apps/package-and-deploy/publish-first-app>
   - 会社などで管理されているパソコンでは、管理者の設定で実行できないことがあります。
5. 黒い画面が開いて「排他モードの確認もしますか？」と聞かれたら、答えを入力して Enter キーを押します。
   - Enter だけ、または `y`：確認する
   - `n`：確認しない
   - それ以外を入力すると、もう一度同じ質問が出ます。
6. 結果が画面に出て、デスクトップに `solisa-probe-result-….txt` というファイルが保存されます（… の部分は調べた日時で、例は `solisa-probe-result-20000102-030405.txt`）。保存できたら画面に保存した場所が出ます。このファイルを開き、中身をチャットに貼ってください。
   - デスクトップに保存できなかったときは、`solisa-probe.exe` と同じフォルダに保存され、その理由が画面に出ます。
   - どちらにも保存できなかったときは、画面に出た結果を写して貼ってください。
7. 画面に「Enterキーで閉じます」と出たら、Enter キーを押すと閉じます。

### 質問に答えずに実行したいとき

コマンドプロンプトなどから、次の指定をつけて実行できます。

| 指定 | 意味 |
| --- | --- |
| `--exclusive=yes` | 排他モードの確認をする（質問しない） |
| `--exclusive=no` | 排他モードの確認をしない（質問しない） |
| `--no-pause` | 最後に Enter キーを待たない |
| `--out <ファイル>` | 結果の保存先を指定する（指定しなければデスクトップ） |
| `--version` | 道具のバージョンを出して終わる |

## 注意

排他モードを確認すると、その機材で鳴っている他の音が一瞬途切れることがあります。**本番中のパソコンでは `n` を選んでください。**

## 結果に入る情報

機材の名前は入ります。パソコンの名前とユーザー名は入りません。ほかに、道具のバージョン、調べた日時、Windows のバージョンが入ります。

## ライセンス

MIT または Apache-2.0 のどちらかを、利用する方が選べます。内容は [LICENSE-MIT](LICENSE-MIT) と [LICENSE-APACHE](LICENSE-APACHE) にあります。
