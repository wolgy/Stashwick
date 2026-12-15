import type en from '../en/annotate'
import type { Translation } from '../types'

export default {
  notCommittedYet: '未コミット',
  notCommittedYetTip: '未コミット (作業ツリー)',
  asPath: '旧名 {path}',
  clickForDetails: 'クリックで詳細 · ダブルクリックでログに表示',
  showInLog: 'ログで表示',
  annotatePrevious: '前のリビジョンをアノテーション',
  copyRevision: 'リビジョン番号をコピー',
  copySubject: '件名をコピー',
  backTip: '新しいリビジョンに戻る',
  back: '戻る',
  atRev: '{rev} 時点',
  workingTree: '作業ツリー',
  lineCount: { other: '{n} 行' },
  commitCount: { other: '{n} 個のコミット' },
  firstAnnotated: { other: '先頭 {n} 行をアノテーション' },
  annotating: 'アノテーション中…',
  openInEditor: 'エディターで開く',
  emptyFile: '空のファイル',
  workingTreeChanges: '— 作業ツリーの変更',
  annotatePreviousTip: '{rev} 時点の {path} をアノテーション',
  noEarlierRevision: 'これより前のリビジョンはありません',
  copyHash: 'ハッシュをコピー',
  hideDetails: '詳細を隠す',
} satisfies Translation<typeof en>
