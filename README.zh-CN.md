# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · **简体中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

一款可同时处理多个仓库和工作树的 Git 客户端，提供 JetBrains 风格的工具。免费且开源。适合搭配 Git 支持较少的编辑器使用，比如 Zed、Helix 或 Neovim。

<img src="media/worktree.svg" alt="一个工作树从头到尾：创建、审查、压缩合入 master、删除" width="100%">

**一个窗口，多个仓库。** 工作区里的每个仓库及其下的工作树，都显示分支、更改和领先/落后数。可以一次抓取或拉取全部仓库；拉取只做快进。

![工作区总览：三个仓库和两个工作树，其中一个停在合并中](media/overview.png)

**每个任务一个工作树。** 创建时把 `.env` 等文件一并复制进去，逐个文件审查它的改动，再用合并、压缩或变基合回去并删除它。适合同时运行多个编程智能体（coding agent）。

![审查工作树：它自分叉以来的提交和改动的文件，逐个勾选已看过](media/review.png)

**JetBrains 风格的工具。** 按行暂存，在三方合并工具中解决冲突，用分支树和提交图浏览日志，查看任意几行的历史。

![三方合并工具处理 git 文档里的一个冲突](media/merge-tool.png)

**改写历史，不伤共享分支。** 压缩不相邻的提交，修复或改写旧提交，交互式变基。已在远程主分支上的提交永远不会被改写；强制推送只在远程仍是你上次看到的状态时才会成功。

![交互式变基：把 fixup 提交移到它修复的提交下面](media/rebase.png)

**用你自己的 git。** 它调用你已安装的 `git`，因此配置、SSH 密钥、凭据助手、钩子和签名都照常生效。无需账号，没有遥测。

全部功能和键盘快捷键：**[用户指南](guide/README.md)**（英文）。

## 安装

从 [Releases](https://github.com/wolgy/Stashwick/releases) 下载（2–5 MB）：

| macOS | Windows | Linux |
|---|---|---|
| `.dmg`（Apple Silicon、Intel） | `.msi` 或 `-setup.exe` | `.deb`、`.rpm` 或 `.AppImage` |

- **需要 `git` 2.36 或更高版本**，且位于 PATH 中。Ubuntu 22.04 自带 2.34：请从 `git-core` PPA 安装更新的版本。
- **尚未进行代码签名。** macOS 上右键应用 → *打开*（或运行一次 `xattr -cr /Applications/Stashwick.app`）。Windows 上点击 *更多信息 → 仍要运行*。
- **从终端打开：** `stashwick .` 打开你所在的仓库（[各平台的设置](guide/README.md#command-line)）。

如需自行构建，请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。许可证：GPL-3.0-only。
