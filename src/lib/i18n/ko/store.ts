import type en from '../en/store'
import type { Translation } from '../types'

export default {
  loadConfigFailed: '설정을 불러올 수 없습니다: {error}',
  copied: '복사됨: {name}',
  copyFailed: '복사할 수 없습니다: {name}',
  copyToast: '메시지 복사',
  toastCopied: '복사됨',
  copyToastFailed: '메시지를 복사할 수 없습니다',
  notWatching: '{repo}의 변경 사항을 감시하지 않고 대신 몇 초마다 확인합니다',
  opFailed: '{title} 실패:\n{error}',
  signInTitle: '로그인',
  signInMessage: '계속하려면 Git에 답해야 합니다:',
  signInSecret: '비밀번호, 토큰 또는 암호',
  signInText: '답변',
  signIn: '로그인',
  signInHostTitle: '알 수 없는 호스트',
  signInHostMessage: '이 호스트에 처음 연결합니다. 연결하기 전에 지문을 확인하세요. 수락하면 known hosts에 추가됩니다.',
  signInConnect: '연결',
  gitTooOld:
    'Stashwick에는 Git {min} 이상이 필요하지만 사용 중인 Git은 {version}입니다. 워크트리가 표시되지 않습니다. 더 새로운 Git을 설치하거나 설정 → Git 실행 파일에서 선택하세요.',
  reposAdded: { other: '{workspace}에 저장소 {count}개를 추가했습니다' },
  openRepoFailed: '저장소를 열 수 없습니다',
  repoAdded: '{workspace}에 {repo}을(를) 추가했습니다',
} satisfies Translation<typeof en>
