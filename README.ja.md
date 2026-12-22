# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · **日本語** · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

多数のリポジトリとワークツリーを同時に扱うための Git クライアントで、JetBrains スタイルのツールを備えています。無料のオープンソースです。Zed、Helix、Neovim など、Git の機能が少ないエディターと並べて使うためのものです。

<img src="media/worktree.svg" alt="ワークツリーの最初から最後まで：作成、レビュー、master へのスカッシュ、削除" width="100%">

**多数のリポジトリを 1 つのウィンドウで。** ワークスペースの各リポジトリと、その下のワークツリーに、ブランチ、変更、ahead/behind が表示されます。すべてを一度にフェッチ・プルでき、プルは fast-forward のみです。

![ワークスペースの概要：3 つのリポジトリと 2 つのワークツリー、うち 1 つはマージ中](media/overview.png)

**タスクごとに 1 つのワークツリー。** `.env` などのファイルをコピーして作成し、変更をファイルごとに確認してから、マージ・スカッシュ・リベースで取り込んで削除します。複数のコーディングエージェントを並行して動かすのに便利です。

![ワークツリーのレビュー：分岐以降のコミットと変更ファイル、読んだものにチェック](media/review.png)

**JetBrains スタイルのツール。** 1 行単位のステージ、3 ウェイマージツールでのコンフリクト解決、ブランチツリーとグラフ付きのログ、任意の行の履歴。

![git のドキュメントのコンフリクトを 3 ウェイマージツールで解決](media/merge-tool.png)

**共有ブランチを傷つけない履歴の書き換え。** 隣接していないコミットのスカッシュ、古いコミットへの fixup や reword、対話的リベース。リモートのメインブランチにあるコミットは決して書き換えず、強制プッシュはリモートが最後に見たときのままの場合にだけ通ります。

![対話的リベース：fixup を修正対象のコミットの下へ移動](media/rebase.png)

**あなたの git をそのまま。** インストール済みの `git` を実行するので、設定、SSH キー、認証ヘルパー、フック、署名がいつもどおり動作します。アカウント不要、テレメトリなし。

すべての機能とキーボードショートカット：**[ユーザーガイド](guide/README.md)**（英語）。

## インストール

[Releases](https://github.com/wolgy/Stashwick/releases) からダウンロード（2–5 MB）：

| macOS | Windows | Linux |
|---|---|---|
| `.dmg`（Apple Silicon、Intel） | `.msi` または `-setup.exe` | `.deb`、`.rpm`、`.AppImage` |

- **`git` 2.36 以降が必要**で、PATH 上にあること。Ubuntu 22.04 は 2.34 なので、`git-core` PPA から新しいものを入れてください。
- **まだコード署名されていません。** macOS ではアプリを右クリック → *開く*（または `xattr -cr /Applications/Stashwick.app` を 1 度実行）。Windows では *詳細情報 → 実行* をクリックします。
- **ターミナルから：** `stashwick .` で今いるリポジトリを開きます（[プラットフォームごとの設定](guide/README.md#command-line)）。

自分でビルドする場合は [CONTRIBUTING.md](CONTRIBUTING.md) を参照してください。ライセンス：GPL-3.0-only。
