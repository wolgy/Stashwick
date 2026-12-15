import type en from '../en/rebase'
import type { Translation } from '../types'

export default {
  hintPick: 'コミットを残す',
  hintReword: 'コミットを残し、メッセージを変更する',
  hintEdit: 'このコミットの後で停止してアメンドし、その後「続行」する',
  hintSquash: '上のコミットに結合し、結合したメッセージを編集する',
  hintFixup: '上のコミットに結合し、このコミットのメッセージは破棄する',
  hintDrop: 'コミットを削除する',
  cantCombine: '{hash} は {action} できません: 上に結合先となる残すコミットがありません。',
  allDropped: 'すべてのコミットが drop されています。少なくとも 1 つは残してください。',
  emptyMessage: '{hash} のメッセージが空です。',
  title: '{from} から対話的にリベース',
  help: '古い順: コミットは上から下へ適用されます。squash と fixup は、コミットを上にある残すコミットに結合します。ドラッグまたは Alt+↑/↓ で並べ替え、P R E S F D でアクションを設定します。',
  dragToReorder: 'ドラッグで並べ替え',
  squashedInto: '{hash} {subject} に squash',
  fixedUpInto: '{hash} {subject} に fixup',
  intoHash: '→ {hash}',
  nothingToCombineInto: '結合先がありません',
  alreadyPushedTo: '{upstream} にプッシュ済み',
  pushed: 'プッシュ済み',
  rewordInCombined: '新しいメッセージは下の結合メッセージで設定します。',
  newCommitMessage: '新しいコミットメッセージ',
  combinedFor: {
    other: '<code>{hash}</code> + {count} 個のコミット ({hashes}) の結合メッセージ',
  },
  rebuildMessage: 'コミットメッセージから作り直す',
  reset: 'リセット',
  allPushed: 'これらのコミットはすでに {upstream} にプッシュされています。リベース後は強制プッシュが必要です。',
  somePushed: {
    other: 'これらのうち {count} 個のコミットはすでに {upstream} にプッシュされています。リベース後は強制プッシュが必要です。',
  },
  editStops: 'edit を指定した各コミットの後でリベースが停止します。アメンドしてから、バナーの「続行」をクリックしてください。',
  result: {
    other: '結果: {count} 個のコミット (現在 {now} 個)。未コミットの変更はスタッシュされ、復元されます。',
  },
  undoAll: '一覧への変更をすべて元に戻す',
  startOver: 'やり直す',
  rebasing: 'リベース中…',
  startRebasing: 'リベースを開始',
} satisfies Translation<typeof en>
