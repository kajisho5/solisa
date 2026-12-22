# このリポで作業するAIへの決まり

SOLISA（Shared Open Layer for Isolated, Synchronized Audio）のリポ。
作業を始める前に、この文書と `docs/PLAN.md` を最後まで読む。設計の背景は `docs/DESIGN.md`。

## 1. いま着手してよい範囲

- イシュー #1〜#7（下調べの道具）は完了した。**いま AI が着手してよいイシューはない。**
- #8 は人の作業（実機での実行）。#9〜#12 は未承認で、**着手禁止**。持ち主の承認が出たら、この節と `docs/PLAN.md` の表を直してから、番号の小さい順に1つずつ進める。
- イシューに書かれていないことはやらない。「ついでの改善」「頼まれていない機能」「周辺の書き直し」は禁止。良い案を思いついたら、イシューにコメントで提案するだけにする。

## 2. 1つのイシューの進め方

1. イシューを読む。「先に終わっている必要があるイシュー」が閉じているか確かめる。
   `gh api repos/kajisho5/solisa/issues/<番号> --jq '{state, title}'`
2. `main` を最新にして、作業用の枝を作る。名前は `issue-<番号>-<短い英語>`（例：`issue-2-report`）。
3. イシューの「触るファイル」だけを変える。
4. イシューの「受け入れ条件」を、**自分で1つずつ実行して**確かめる。実行していないものに印を付けない。
5. コミットして枝を push し、PR を作る（作り方は下）。PR の説明の最後に `Closes #<番号>` と書く。
6. CI の成功を確かめる（見方は下）。失敗したら原因を直す。確認を弱めて通すのは禁止。
7. 成功したら PR を `main` に入れる。イシューが閉じたことを確かめる。
   - PR を `main` に入れる操作は、持ち主の許可済み（2026年11月29日）。CI が成功していれば自分で入れてよい。
   - それでも安全装置に拒否された場合は、**回避しない。** PR のURLを報告して止まる。次のイシューは、前の PR が `main` に入るまで始めない。
8. 完了報告を書く（形は「7. 報告」）。

`main` に直接 push しない。1つのイシューにつき、枝も PR も1つ。

## 3. GitHub の操作（この環境の制約）

この作業環境では `gh pr create`、`gh issue create`、`gh pr view` などは**失敗する**（GraphQL が使えない。確認済み）。代わりに `gh api` で REST を呼ぶ。

```bash
# PR を作る
gh api repos/kajisho5/solisa/pulls -f title='<題>' -f head='<枝の名前>' -f base='main' -f body='<説明>'

# CI の結果を見る（<sha> は枝の先頭のコミット）
gh api "repos/kajisho5/solisa/commits/<sha>/check-runs" --jq '.check_runs[] | {name, status, conclusion}'

# 失敗した作業の記録を読む
gh api "repos/kajisho5/solisa/actions/runs?per_page=5" --jq '.workflow_runs[] | {id, name, head_branch, status, conclusion}'
gh api "repos/kajisho5/solisa/actions/runs/<run_id>/jobs" --jq '.jobs[] | {id, name, conclusion}'
gh api "repos/kajisho5/solisa/actions/jobs/<job_id>/logs"

# PR を main に入れる
gh api -X PUT "repos/kajisho5/solisa/pulls/<PR番号>/merge" -f merge_method='squash'

# イシューにコメントする
gh api "repos/kajisho5/solisa/issues/<番号>/comments" -f body='<本文>'
```

上の呼び出しのうち、この環境で実際に動くと確認済みなのは「イシューの作成」「一覧の取得」「PR の作成」「CI の結果の取得」「PR を main に入れる」（持ち主の許可後）。ほかが動かなかった場合は、別の方法を勝手に探し回らず、**何が動かなかったかを事実として報告して止まる。**

## 4. コミット

- 作者のメールは `info@seventh-well.com`、名前は `SEVENTHWELL`。作業の最初に設定する。
  `git config user.email info@seventh-well.com && git config user.name SEVENTHWELL`
- コミットの文は日本語で、何をなぜ変えたかを1〜3行で書く。

## 5. 品質の決まり（破ったらやり直し）

- **ごまかしの禁止**：エラーを握りつぶさない。試験を通すためだけの仮の値・雑な代用・失敗を無視する指定を入れない。原因を直す。
- `unwrap` `expect` は試験の中でだけ使う。
- 取れなかった値を「それらしい値」で埋めない。取れなかったことを理由つきで残す。
- 依存部品を足さない。Rust や部品のバージョンを上げない。必要だと思ったら、提案だけする。
- `unsafe` は小さな関数に閉じ込め、なぜ安全かを日本語の注釈で書く。
- 例や試験のデータに、実在の名前（人・会社・会場・案件・機材の実名）を使わない。架空の名前だけ。

## 6. 事実の決まり

- **記憶で書かない。** Windows の機能の名前と引数、部品の使い方、アクションのバージョン、画面の文言は、公式の資料か実際の型チェックで確かめる。確かめたURLを PR の説明に書く。
- イシューの記述と現実が食い違ったとき（機能の名前や引数の形が違う、など）は、現実に合わせる。**ただし食い違いの内容を PR の説明に必ず書く。** 範囲（何を作るか）を変える理由にはしない。
- 判断に迷ったら、推測で進めない。イシューにコメントで質問を書いて止まる。

## 7. 報告

PR の説明と完了報告は、次の形で書く。

```
## 変更点
（3行以内）

## 確かめたこと
（実行したコマンドと結果）

## 確かめられていないこと
（実機での動作、Windows 上での実行、など。無ければ「なし」と書かず、本当に無いか考え直す）

## イシューとの食い違い
（あれば。無ければ「なし」）

Closes #<番号>
```

## 8. 言葉遣い

- 文書・コミット・PR・画面の表示は、分かりやすい日本語で書く。英語や専門用語を並べない。
- **「版」という字を使わない。必ず「バージョン」と書く。**
- 持ち主への操作のお願いが必要なときは、画面の直接のURLと、押す場所をセットで書く。自分でできることは頼まない。

## 9. よく使う確認のコマンド

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all

# Windows 向けの型チェック（Linux の作業環境でも実行できる）
cargo check -p solisa-probe --target x86_64-pc-windows-msvc
cargo clippy -p solisa-probe --target x86_64-pc-windows-msvc -- -D warnings
```

Windows 向けの実行ファイルは、この作業環境では**動かせない**。実際に動かす確認は GitHub の Windows の実行環境（#6）で行う。音の機材がつながった状態での確認は、持ち主の実機（#8）でしかできない。この2つを、確かめたことのように書かない。
