import type en from '../en/compare'
import type { Translation } from '../types'

export default {
  sameCommit: '{a} と {b} は同じコミット ({hash}) を指しています。比較するものはありません。',
  alreadyContained: '{b} はすでに {a} に含まれているため、マージベース以降に追加されたものはありません。2 つの違いを見るには「直接の差分」に切り替えてください。',
  ownBaseRemote: '{branch} はベースブランチ自体です。{remote} にないもの (未プッシュのコミット) と未コミットの変更を表示しています。',
  ownBaseLocal: '{branch} はベースブランチ自体です。未コミットの変更のみを表示しています。',

  changedFiles: '変更されたファイル',
  changesSinceMergeBase: 'マージベース {hash} 以降の変更',
  changedFilesDirect: '変更されたファイル (直接の差分)',

  showInLog: 'ログで表示',
  copyRevisionNumber: 'リビジョン番号をコピー',
  copySubject: '件名をコピー',

  allViewed: 'すべてのファイルを確認済みです',
  noUnviewedAfter: 'これより後に未確認のファイルはありません',
  noUnviewedBefore: 'これより前に未確認のファイルはありません',

  showDiff: '差分を表示',
  annotateAt: '{rev} 時点でアノテーション',
  annotate: 'アノテーション',
  showHistory: '履歴を表示',
  copyPath: 'パスをコピー',

  workingTreeOnlyB: '作業ツリーは B にのみ指定できます',
  swap: 'A と B を入れ替え',
  mergeBaseMode: 'マージベース以降の変更',
  mergeBaseModeTitle: 'A から分岐して以降に B が追加したもの (git diff A...B): ブランチのレビュー用',
  directMode: '直接の差分',
  directModeTitle: 'A と B の間のすべての違い (git diff A B)',
  comparing: '比較中…',
  mergeBase: 'マージベース',
  mergeBaseTitle: 'A と B のマージベース (共通の祖先): {hash}',
  review: 'レビュー',
  reviewTitle: '変更をレビュー: ベースブランチ (A) とこのチェックアウトの作業ツリー (B) を、マージベース以降で比較',

  commitsOnlyIn: '{inRef} にあり {notRef} にない',
  commitsOnlyInTitle: '{inRef} にあり {notRef} にないコミット',
  noCommits: 'コミットがありません',
  clickToShowInLog: 'クリックでログに表示',
  onlyNewest: { other: '最新の {n} 個のコミットのみ表示しています。' },
  sameCommitEmpty: '同じコミット',
  noDifferences: '違いはありません',
} satisfies Translation<typeof en>
