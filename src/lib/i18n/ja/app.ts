import type en from '../en/app'
import type { Translation } from '../types'

export default {
  welcome: '左のボタンからリポジトリを追加、クローン、または初期化して始めましょう。',
  welcomeWorkspaces: 'ワークスペースは関連するリポジトリをまとめます。左上のセレクターで切り替えます。',
  shortcutsHint:
    '{mod}K コミット · {mod}Shift+K プッシュ · {mod}T プル · {mod}Shift+F / {mod}Shift+T すべてフェッチ / すべてプル · {mod}B ブランチ · {mod}L ログ · {mod}F ログを検索 · {mod}1–9 リポジトリ切り替え · F5 更新',

  worktreesTitle: 'ワークツリー: 一覧、追加、オープン、削除',
  branchesTitle: 'ブランチ ({shortcut})',
  showSidebar: 'サイドバーを表示 ({shortcut})',
  commitTab: 'コミット',
  logTab: 'ログ',
  annotateTab: 'アノテーション: {name}',
  annotateTabTitle: '{path} をアノテーション',
  compareTab: '比較: {a} ↔ {b}',
  compareTabTitle: '{a} ↔ {b} を比較',
  overviewTab: '概要',
  overviewTabTitle: 'ワークスペース概要: すべてのリポジトリとワークツリー',
  review: 'レビュー',
  reviewTitle: '変更をレビュー: このチェックアウトをマージベース以降のベースブランチと比較 (未コミット・未追跡のファイルを含む)',
  finish: '完了…',
  finishTitle:
    'ワークツリーを完了: このワークツリーのブランチをベースブランチにマージ、スカッシュ、またはリベースしてから、ワークツリーを削除し、ブランチも削除します',
  finishBranchTitle:
    'ブランチを完了: このブランチをベースブランチにマージ、スカッシュ、またはリベースしてから、ベースブランチに切り替え、このブランチを削除します',
  fetch: 'フェッチ',
  fetchTitle: 'すべてのリモートをフェッチ',
  pull: 'プル',
  pullTitle: 'プル ({shortcut}) — 右クリックでオプション',
  pullOptions: 'オプションを指定してプル…',
  push: 'プッシュ',
  pushTitle: 'プッシュ ({shortcut})',
  stash: 'スタッシュ',
  stashTitle: '変更をスタッシュ',
  stashes: 'スタッシュ…',
  stashesTitle: 'スタッシュ一覧',
  refreshTitle: '更新 (F5)',
  settings: '設定',

  mergeInProgress: 'マージ中',
  rebaseInProgress: 'リベース中',
  cherryPickInProgress: 'チェリーピック中',
  revertInProgress: 'リバート中',
  conflictedFiles: { other: 'コンフリクトのあるファイル {count} 個' },
  resolveConflicts: 'コンフリクトを解決…',

  ready: '準備完了',
  cancelOpTitle: '{title} を中止',
  tracking: '{upstream} を追跡中',
  trackingGone: '{upstream} を追跡中 (削除済み)',
  console: 'コンソール',
} satisfies Translation<typeof en>
