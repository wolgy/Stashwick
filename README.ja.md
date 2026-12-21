# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · **日本語** · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

多数のリポジトリとワークツリーを同時に扱うための、無料のオープンソース Git デスクトップクライアントです。JetBrains IDE スタイルの Git ツールを備えています。Git の基本機能しかないエディター (Zed、Helix、Neovim など) と組み合わせて使えます。

- **多数のリポジトリとワークツリーを 1 つのウィンドウで。** サイドバーにワークスペース内のすべてのリポジトリが並び、その下にリンクされたワークツリーが表示されます。それぞれブランチ、変更、ahead/behind を確認できます。ワークツリーの作成、オープン、ロック、移動、削除もアプリから行えます。
- **JetBrains スタイルの Git ツール。** 1 行単位・hunk 単位のステージ、コミットグラフの閲覧、3 ウェイマージツールでのコンフリクト解決、(隣接していないものも含む) コミットのスカッシュ、検索できるポップアップでのブランチ切り替えが可能です。
- **アカウント不要、サブスクリプション不要、テレメトリなし。** GPL-3.0。インストール済みの `git` をそのまま実行するので、既存の設定、SSH キー、認証ヘルパー、フック、署名がいつもどおり動作します。

Tauri 2 (Rust) と Svelte 5 で作られています。インストーラーは約 2〜5 MB です。

## 主な機能

- **多数のリポジトリを 1 つのワークスペースで。** Fetch All / Pull All（fast-forward のみ。危険なものはスキップ）、対応が必要なものの一覧、大きなワークスペース向けのセクション。
- **タスクごとに 1 つのワークツリーを、最初から最後まで。** `.env` などのファイルをコピーして作成し、分岐以降の変更をすべてファイルごとに確認して読んだものにチェックを付け、マージ・スカッシュ・リベースで取り込んでから、ワークツリーとブランチを削除します。複数のコーディングエージェントを並行して動かすのに向いています。
- **安心して履歴を書き換え。** 隣接していないコミットのスカッシュ、古いコミットへの fixup、エディターを開かない対話的リベース、コミットの取り消し。共有のメインブランチにあるコミットの書き換えは拒否します。
- **理由を説明するプッシュ。** プッシュが拒否されると、手元にないコミットとその作者を一覧表示します。強制プッシュは表示したコミットに固定され、保護されたブランチには決して行いません。
- そのほか：行・hunk 単位のステージ、3 ウェイマージツール、単語単位の差分と画像の差分、行の履歴付きの blame、IntelliJ IDEA と同じ描き方のコミットグラフ（`#123` やトラッカーのキーはリンクに）、ブランチのメニューからのプルリクエスト作成、ターミナルからの `stashwick .`、7 言語。

すべての機能（領域ごと、キーボードショートカット付き）：**[ユーザーガイド](guide/README.md)**（英語）。

## インストール

[Releases](https://github.com/wolgy/Stashwick/releases) ページから、お使いのプラットフォーム用のインストーラーをダウンロードしてください。

- **macOS**: `.dmg` (Apple Silicon と Intel)
- **Windows**: `.msi` または `-setup.exe`
- **Linux**: `.deb`、`.rpm`、`.AppImage`

Stashwick には、`git` 2.36 以降がインストールされ、PATH 上にあることが必要です（Ubuntu 22.04 は 2.34 なので、`git-core` PPA から新しいものを入れてください）。古い git では起動時に警告が出て、ワークツリーが一覧表示されません。

ビルドはまだコード署名されていないため、初回起動時には次の対応が必要です。

- **macOS** では、アプリが「壊れている」または「開けない」と表示されることがあります。その場合はアプリを右クリック → *開く* (*Open*)、または `xattr -cr /Applications/Stashwick.app` を 1 度実行してください。
- **Windows** の SmartScreen では、*詳細情報 → 実行* (*More info → Run anyway*) をクリックします。

自分でビルドする場合は [CONTRIBUTING.md](CONTRIBUTING.md) を参照してください。

### コマンドライン

各プラットフォームで `stashwick` コマンドを使えるようにする方法：[ユーザーガイド → Command line](guide/README.md#command-line)（英語）。

```sh
stashwick .               # the repository you are in (any folder or file inside it)
stashwick ~/code/api      # another one
stashwick                 # same as `stashwick .`
```

## ライセンス

GPL-3.0-only。[LICENSE](LICENSE) を参照してください。
