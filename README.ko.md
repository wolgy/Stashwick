# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · **한국어** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

여러 저장소와 워크트리를 한꺼번에 다루기 위한 Git 클라이언트로, JetBrains 스타일의 도구를 제공합니다. 무료 오픈소스입니다. Zed, Helix, Neovim처럼 Git 기능이 적은 편집기 옆에 두고 쓰도록 만들었습니다.

<img src="media/worktree.svg" alt="워크트리의 처음부터 끝까지: 만들기, 검토, master로 스쿼시, 제거" width="100%">

**하나의 창에서 여러 저장소.** 워크스페이스의 모든 저장소와 그 아래 워크트리마다 브랜치, 변경 사항, ahead/behind가 표시됩니다. 한 번에 모두 페치하거나 풀할 수 있으며, 풀은 fast-forward만 합니다.

![워크스페이스 개요: 저장소 세 개와 워크트리 두 개, 그중 하나는 병합 중](media/overview.png)

**작업마다 워크트리 하나.** `.env` 같은 파일을 복사해 넣으며 만들고, 바뀐 것을 파일별로 검토한 뒤 병합·스쿼시·리베이스로 반영하고 지웁니다. 여러 코딩 에이전트를 나란히 돌릴 때 편합니다.

![워크트리 검토: 분기 이후의 커밋과 바뀐 파일, 읽은 파일에 표시](media/review.png)

**JetBrains 스타일의 도구.** 줄 단위 스테이징, 3-way 병합 도구로 충돌 해결, 브랜치 트리와 그래프가 있는 로그, 원하는 줄의 히스토리.

![git 문서의 충돌을 푸는 3-way 병합 도구](media/merge-tool.png)

**공유 브랜치를 해치지 않는 히스토리 편집.** 떨어져 있는 커밋 스쿼시, 이전 커밋 fixup과 reword, 대화형 리베이스. 원격 메인 브랜치에 있는 커밋은 절대 다시 쓰지 않으며, 강제 푸시는 원격이 마지막으로 본 상태 그대로일 때만 통과합니다.

![대화형 리베이스: fixup을 고치는 대상 커밋 아래로 이동](media/rebase.png)

**내 git 그대로.** 설치된 `git`을 실행하므로 설정, SSH 키, 자격 증명 도우미, 훅, 서명이 평소처럼 동작합니다. 계정도 텔레메트리도 없습니다.

모든 기능과 키보드 단축키: **[사용자 가이드](guide/README.md)**(영어).

## 설치

[Releases](https://github.com/wolgy/Stashwick/releases)에서 내려받으세요(2–5 MB).

| macOS | Windows | Linux |
|---|---|---|
| `.dmg` (Apple Silicon, Intel) | `.msi` 또는 `-setup.exe` | `.deb`, `.rpm`, `.AppImage` |

- **`git` 2.36 이상이 필요**하며 PATH에 있어야 합니다. Ubuntu 22.04에는 2.34가 들어 있으니 `git-core` PPA에서 더 새로운 버전을 설치하세요.
- **아직 코드 서명이 없습니다.** macOS에서는 앱을 우클릭 → *열기*(또는 `xattr -cr /Applications/Stashwick.app`을 한 번 실행). Windows에서는 *추가 정보 → 실행*을 클릭하세요.
- **터미널에서:** `stashwick .`은 현재 있는 저장소를 엽니다([플랫폼별 설정](guide/README.md#command-line)).

직접 빌드하려면 [CONTRIBUTING.md](CONTRIBUTING.md)를 참고하세요. 라이선스: GPL-3.0-only.
