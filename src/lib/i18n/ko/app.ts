import type en from '../en/app'
import type { Translation } from '../types'

export default {
  welcome: '왼쪽의 버튼으로 저장소를 추가, 복제 또는 초기화해 시작하세요.',
  welcomeWorkspaces: '워크스페이스는 관련된 저장소를 묶습니다. 왼쪽 위의 선택기로 전환하세요.',
  shortcutsHint:
    '{mod}K 커밋 · {mod}Shift+K 푸시 · {mod}T 풀 · {mod}Shift+F / {mod}Shift+T 모두 페치 / 모두 풀 · {mod}B 브랜치 · {mod}L 로그 · {mod}F 로그 검색 · {mod}1–9 저장소 전환 · F5 새로 고침',

  worktreesTitle: '워크트리: 목록, 추가, 열기, 제거',
  branchesTitle: '브랜치({shortcut})',
  showSidebar: '사이드바 표시({shortcut})',
  commitTab: '커밋',
  logTab: '로그',
  annotateTab: '어노테이트: {name}',
  annotateTabTitle: '{path} 어노테이트',
  compareTab: '비교: {a} ↔ {b}',
  compareTabTitle: '{a} ↔ {b} 비교',
  overviewTab: '개요',
  overviewTabTitle: '워크스페이스 개요: 모든 저장소와 워크트리',
  review: '리뷰',
  reviewTitle:
    '변경 사항 리뷰: 이 체크아웃을 병합 기준점 이후 기준 브랜치와 비교합니다. 커밋하지 않은 파일과 추적되지 않는 파일도 포함합니다',
  finish: '마무리…',
  finishTitle:
    '워크트리 마무리: 이 워크트리의 브랜치를 기준 브랜치에 병합, 스쿼시 또는 리베이스한 뒤 워크트리를 제거하고 브랜치를 삭제합니다',
  finishBranchTitle:
    '브랜치 마무리: 이 브랜치를 기준 브랜치에 병합, 스쿼시 또는 리베이스한 뒤 기준 브랜치로 전환하고 이 브랜치를 삭제합니다',
  fetch: '페치',
  fetchTitle: '모든 원격 페치',
  pull: '풀',
  pullTitle: '풀({shortcut}) — 우클릭하면 옵션 선택',
  pullOptions: '옵션을 지정하여 풀…',
  push: '푸시',
  pushTitle: '푸시({shortcut})',
  stash: '스태시',
  stashTitle: '변경 사항 스태시',
  stashes: '스태시…',
  stashesTitle: '스태시 목록',
  refreshTitle: '새로 고침(F5)',
  settings: '설정',

  mergeInProgress: '병합 진행 중',
  rebaseInProgress: '리베이스 진행 중',
  cherryPickInProgress: '체리픽 진행 중',
  revertInProgress: '리버트 진행 중',
  conflictedFiles: { other: '충돌 파일 {count}개' },
  resolveConflicts: '충돌 해결…',

  ready: '준비됨',
  cancelOpTitle: '{title} 중지',
  tracking: '{upstream} 추적 중',
  trackingGone: '{upstream} 추적 중(사라짐)',
  console: '콘솔',
} satisfies Translation<typeof en>
