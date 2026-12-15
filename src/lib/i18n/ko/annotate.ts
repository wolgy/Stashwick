import type en from '../en/annotate'
import type { Translation } from '../types'

export default {
  notCommittedYet: '아직 커밋되지 않음',
  notCommittedYetTip: '아직 커밋되지 않음(워킹 트리)',
  asPath: '{path}(으)로',
  clickForDetails: '클릭하면 자세히 보기 · 더블클릭하면 로그에서 보기',
  showInLog: '로그에서 보기',
  annotatePrevious: '이전 리비전 어노테이트',
  copyRevision: '리비전 번호 복사',
  copySubject: '제목 복사',
  backTip: '더 최근 리비전으로 돌아가기',
  back: '뒤로',
  atRev: '{rev} 시점',
  workingTree: '워킹 트리',
  lineCount: { other: '{n}줄' },
  commitCount: { other: '커밋 {n}개' },
  firstAnnotated: { other: '처음 {n}줄만 어노테이트됨' },
  annotating: '어노테이트하는 중…',
  openInEditor: '편집기에서 열기',
  emptyFile: '빈 파일',
  workingTreeChanges: '— 워킹 트리의 변경 사항',
  annotatePreviousTip: '{rev} 시점의 {path} 어노테이트',
  noEarlierRevision: '이전 리비전 없음',
  copyHash: '해시 복사',
  hideDetails: '자세히 숨기기',
} satisfies Translation<typeof en>
