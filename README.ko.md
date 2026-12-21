# Stashwick

[![CI](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml/badge.svg)](https://github.com/wolgy/Stashwick/actions/workflows/ci.yml)

[English](README.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · **한국어** · [Español](README.es.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

여러 저장소와 워크트리를 한꺼번에 다루기 위한 무료 오픈소스 데스크톱 Git 클라이언트입니다. JetBrains IDE 스타일의 Git 도구를 제공하며, 기본적인 Git 기능만 갖춘 편집기(Zed, Helix, Neovim 등)와 함께 쓰기 좋습니다.

- **하나의 창에서 여러 저장소와 워크트리를 관리합니다.** 사이드바에 워크스페이스의 모든 저장소가 나열되고, 그 아래에 연결된 워크트리가 브랜치, 변경 사항, ahead/behind와 함께 표시됩니다. 워크트리의 생성, 열기, 잠금, 이동, 제거를 앱에서 바로 할 수 있습니다.
- **JetBrains 스타일의 Git 도구.** 줄 또는 헝크 단위 스테이징, 커밋 그래프 탐색, 3-way 병합 도구를 이용한 충돌 해결, 떨어져 있는 커밋까지 포함한 커밋 스쿼시, 검색 가능한 팝업에서의 브랜치 전환을 지원합니다.
- **계정, 구독, 텔레메트리가 없습니다.** GPL-3.0 라이선스입니다. 설치된 `git`을 그대로 실행하므로 기존 설정, SSH 키, 자격 증명 도우미, 훅, 서명이 모두 평소처럼 동작합니다.

Tauri 2(Rust)와 Svelte 5로 만들었으며, 설치 파일은 약 2~5MB입니다.

## 주요 기능

- **여러 저장소를 하나의 워크스페이스에서.** Fetch All / Pull All(fast-forward만, 위험한 것은 건너뜀), 처리가 필요한 항목을 보여 주는 개요, 큰 워크스페이스를 위한 섹션.
- **작업마다 워크트리 하나, 처음부터 끝까지.** `.env` 같은 파일을 복사해 넣으며 만들고, 분기 이후 바뀐 모든 것을 파일별로 검토하며 읽은 파일에 표시하고, 병합·스쿼시·리베이스로 반영한 뒤 워크트리와 브랜치를 지웁니다. 여러 코딩 에이전트를 나란히 돌릴 때 알맞습니다.
- **두려움 없이 히스토리 다시 쓰기.** 떨어져 있는 커밋 스쿼시, 이전 커밋에 fixup, 편집기 없는 대화형 리베이스, 커밋 되돌리기. 공유 메인 브랜치에 이미 있는 커밋은 거부됩니다.
- **이유를 알려 주는 푸시.** 푸시가 거부되면 내게 없는 커밋과 그 작성자를 보여 줍니다. 강제 푸시는 화면에서 본 커밋에 고정되며 보호된 브랜치에는 절대 하지 않습니다.
- 그 밖에: 줄·헝크 단위 스테이징, 3-way 병합 도구, 단어 단위 diff와 이미지 diff, 줄 히스토리가 있는 blame, IntelliJ IDEA처럼 그리는 커밋 그래프(`#123`과 트래커 키는 링크로), 브랜치 메뉴에서 풀 리퀘스트 만들기, 터미널에서 `stashwick .`, 7개 언어.

모든 기능(영역별, 키보드 단축키 포함): **[사용자 가이드](guide/README.md)**(영어).

## 설치

[Releases](https://github.com/wolgy/Stashwick/releases) 페이지에서 사용 중인 플랫폼용 설치 파일을 내려받으세요.

- **macOS**: `.dmg` (Apple Silicon 및 Intel)
- **Windows**: `.msi` 또는 `-setup.exe`
- **Linux**: `.deb`, `.rpm`, `.AppImage`

Stashwick을 쓰려면 `git` 2.36 이상이 설치되어 있고 PATH에 있어야 합니다(Ubuntu 22.04에는 2.34가 들어 있으니 `git-core` PPA에서 더 새로운 버전을 설치하세요). 더 오래된 git에서는 시작할 때 경고하고 워크트리가 표시되지 않습니다.

빌드에 아직 코드 서명이 되어 있지 않으므로 처음 실행할 때 다음과 같이 하세요.

- **macOS**에서 앱이 "손상되었다" 또는 "열 수 없다"고 표시될 수 있습니다. 앱을 우클릭 → *열기*(*Open*)를 선택하거나 `xattr -cr /Applications/Stashwick.app`을 한 번 실행하세요.
- **Windows** SmartScreen: *추가 정보 → 실행*(*More info → Run anyway*)을 클릭하세요.

직접 빌드하려면 [CONTRIBUTING.md](CONTRIBUTING.md)를 참고하세요.

### 명령줄

플랫폼별로 `stashwick` 명령을 쓰는 방법: [사용자 가이드 → Command line](guide/README.md#command-line)(영어).

```sh
stashwick .               # the repository you are in (any folder or file inside it)
stashwick ~/code/api      # another one
stashwick                 # same as `stashwick .`
```

## 라이선스

GPL-3.0-only. [LICENSE](LICENSE)를 참고하세요.
