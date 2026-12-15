import type en from '../en/rebase'
import type { Translation } from '../types'

export default {
  hintPick: '커밋 유지',
  hintReword: '커밋을 유지하고 메시지 변경',
  hintEdit: '이 커밋 다음에 멈춰 amend한 뒤 계속',
  hintSquash: '위 커밋에 합치고 합쳐진 메시지 편집',
  hintFixup: '위 커밋에 합치고 이 커밋의 메시지는 버림',
  hintDrop: '커밋 제거',
  cantCombine: '{hash}에 {action}을(를) 적용할 수 없습니다. 위에 합칠 수 있는 유지된 커밋이 없습니다.',
  allDropped: '모든 커밋이 drop되었습니다. 최소 하나는 유지하세요.',
  emptyMessage: '{hash}의 메시지가 비어 있습니다.',
  title: '{from}부터 인터랙티브 리베이스',
  help: '오래된 커밋부터: 위에서 아래로 적용됩니다. squash와 fixup은 커밋을 바로 위의 유지된 커밋에 합칩니다. 드래그하거나 Alt+↑/↓로 순서를 바꾸고, P R E S F D로 동작을 지정합니다.',
  dragToReorder: '드래그하여 순서 변경',
  squashedInto: '{hash} {subject}에 squash됨',
  fixedUpInto: '{hash} {subject}에 fixup됨',
  intoHash: '→ {hash}',
  nothingToCombineInto: '합칠 대상 없음',
  alreadyPushedTo: '이미 {upstream}에 푸시됨',
  pushed: '푸시됨',
  rewordInCombined: '새 메시지는 아래의 통합 메시지에서 지정합니다.',
  newCommitMessage: '새 커밋 메시지',
  combinedFor: {
    other: '<code>{hash}</code> + 커밋 {count}개({hashes})의 통합 메시지',
  },
  rebuildMessage: '커밋 메시지로 다시 만들기',
  reset: '초기화',
  allPushed: '이 커밋들은 이미 {upstream}에 푸시되었습니다. 리베이스한 뒤에는 강제 푸시해야 합니다.',
  somePushed: {
    other: '이 커밋 중 {count}개는 이미 {upstream}에 푸시되었습니다. 리베이스한 뒤에는 강제 푸시해야 합니다.',
  },
  editStops: '리베이스는 edit로 표시된 커밋마다 멈춥니다. 커밋을 amend한 뒤 배너에서 계속을 클릭하세요.',
  result: {
    other: '결과: 커밋 {count}개(현재 {now}개). 커밋하지 않은 변경 사항은 스태시되었다가 복원됩니다.',
  },
  undoAll: '목록의 모든 변경 취소',
  startOver: '처음부터 다시',
  rebasing: '리베이스하는 중…',
  startRebasing: '리베이스 시작',
} satisfies Translation<typeof en>
