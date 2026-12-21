# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · **简体中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

一款免费、开源的桌面 Git 客户端，可同时处理多个仓库和工作树，并提供 JetBrains IDE 风格的 Git 工具。适合与只带基础 Git 支持的编辑器（Zed、Helix、Neovim……）搭配使用。

- **一个窗口管理多个仓库和工作树。** 侧边栏列出工作区中的每个仓库，其关联的工作树显示在仓库下方，并标出各自的分支、更改和领先/落后数。可以直接在应用内创建、打开、锁定、移动和移除工作树。
- **JetBrains 风格的 Git 工具。** 按单行或按代码块暂存，浏览提交图，在三方合并工具中解决冲突，压缩提交（包括不相邻的提交），并通过可搜索的弹窗切换分支。
- **无需账号，无需订阅，无遥测。** 采用 GPL-3.0 许可。它直接调用你已安装的 `git`，因此现有的配置、SSH 密钥、凭据助手、钩子和签名都照常生效。

基于 Tauri 2 (Rust) 和 Svelte 5 构建，安装包约 2–5 MB。

## 主要功能

- **一个工作区管理多个仓库。** Fetch All / Pull All（仅快进；有风险的仓库会跳过），一张列出需要处理事项的总览表，大型工作区可以分组。
- **每个任务一个工作树，从头到尾。** 创建时把 `.env` 这类文件一并复制进去；逐个文件审查它自分叉以来的全部改动，勾选已看过的文件；用合并、压缩或变基把它合入，再删除工作树和分支。适合同时运行多个编程智能体（coding agent）。
- **放心地改写历史。** 压缩不相邻的提交、修复到更早的提交、无需编辑器的交互式变基、撤销提交；已在共享主分支上的提交会被拒绝改写。
- **会说明原因的推送。** 推送被拒时，列出你缺少的提交及其作者；强制推送锁定在你看到的那个提交上，且绝不会推到受保护的分支。
- 此外：按行和按代码块暂存、三方合并工具、按词高亮的差异和图片差异、带行历史的 blame、和 IntelliJ IDEA 画法一致的提交图（`#123` 和工单号可点击）、从分支菜单创建拉取请求、终端里的 `stashwick .`、7 种语言。

全部功能（按区域，含键盘快捷键）：**[用户指南](guide/README.md)**（英文）。

## 安装

从 [Releases](https://github.com/wolgy/Stashwick/releases) 页面下载适合你平台的安装包：

- **macOS**：`.dmg`（Apple Silicon 和 Intel）
- **Windows**：`.msi` 或 `-setup.exe`
- **Linux**：`.deb`、`.rpm` 或 `.AppImage`

Stashwick 需要已安装 `git` 2.36 或更高版本，且位于 PATH 中（Ubuntu 22.04 自带 2.34，请从 `git-core` PPA 安装更新的版本）。git 版本过旧时，启动时会提示，且不会列出工作树。

安装包尚未进行代码签名，因此首次启动时：

- **macOS** 可能提示应用“已损坏”或“无法打开”。右键应用 → *打开*，或运行一次 `xattr -cr /Applications/Stashwick.app`。
- **Windows** SmartScreen：点击 *更多信息 → 仍要运行*。

如需自行构建，请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。

### 命令行

各平台如何获得 `stashwick` 命令：[用户指南 → Command line](guide/README.md#command-line)（英文）。

```sh
stashwick .               # the repository you are in (any folder or file inside it)
stashwick ~/code/api      # another one
stashwick                 # same as `stashwick .`
```

## 许可证

GPL-3.0-only。参见 [LICENSE](LICENSE)。
