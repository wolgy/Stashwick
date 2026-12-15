import type en from '../en/compare'
import type { Translation } from '../types'

export default {
  sameCommit: '{a}와(과) {b}이(가) 같은 커밋({hash})을 가리키므로 비교할 내용이 없습니다.',
  alreadyContained: '{b}은(는) 이미 {a}에 포함되어 있어 병합 기준점 이후 추가된 내용이 없습니다. 두 쪽의 차이를 보려면 직접 diff로 전환하세요.',
  ownBaseRemote: '{branch}은(는) 기준 브랜치 자체입니다. {remote}에 없는 내용(푸시하지 않은 커밋)과 커밋하지 않은 변경 사항을 보여줍니다.',
  ownBaseLocal: '{branch}은(는) 기준 브랜치 자체입니다. 커밋하지 않은 변경 사항만 보여줍니다.',

  changedFiles: '변경된 파일',
  changesSinceMergeBase: '병합 기준점 {hash} 이후 변경',
  changedFilesDirect: '변경된 파일(직접 diff)',

  showInLog: '로그에서 보기',
  copyRevisionNumber: '리비전 번호 복사',
  copySubject: '제목 복사',

  allViewed: '모든 파일을 확인했습니다',
  noUnviewedAfter: '이 파일 다음에 확인하지 않은 파일이 없습니다',
  noUnviewedBefore: '이 파일 이전에 확인하지 않은 파일이 없습니다',

  showDiff: 'Diff 보기',
  annotateAt: '{rev} 시점으로 어노테이트',
  annotate: '어노테이트',
  showHistory: '히스토리 보기',
  copyPath: '경로 복사',

  workingTreeOnlyB: '워킹 트리는 B에만 지정할 수 있습니다',
  swap: 'A와 B 맞바꾸기',
  mergeBaseMode: '병합 기준점 이후 변경',
  mergeBaseModeTitle: 'B가 A에서 갈라진 이후 추가한 내용(git diff A...B): 브랜치 리뷰용',
  directMode: '직접 diff',
  directModeTitle: 'A와 B 사이의 모든 차이(git diff A B)',
  comparing: '비교하는 중…',
  mergeBase: '병합 기준점',
  mergeBaseTitle: 'A와 B의 병합 기준점(공통 조상): {hash}',
  review: '리뷰',
  reviewTitle: '변경 사항 리뷰: 기준 브랜치(A)를 이 체크아웃의 워킹 트리(B)와 병합 기준점 이후로 비교합니다',

  commitsOnlyIn: '{inRef}에만 있음({notRef}에는 없음)',
  commitsOnlyInTitle: '{inRef}에는 있지만 {notRef}에는 없는 커밋',
  noCommits: '커밋 없음',
  clickToShowInLog: '클릭하면 로그에서 보기',
  onlyNewest: { other: '최신 커밋 {n}개만 표시됩니다.' },
  sameCommitEmpty: '같은 커밋',
  noDifferences: '차이 없음',
} satisfies Translation<typeof en>
