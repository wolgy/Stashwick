import type en from '../en/store'
import type { Translation } from '../types'

export default {
  loadConfigFailed: '設定を読み込めませんでした: {error}',
  copied: '{name} をコピーしました',
  copyFailed: '{name} をコピーできませんでした',
  copyToast: 'メッセージをコピー',
  toastCopied: 'コピーしました',
  copyToastFailed: 'メッセージをコピーできませんでした',
  notWatching: '{repo} の変更を監視していません。代わりに数秒ごとに確認します',
  opFailed: '{title} に失敗しました:\n{error}',
  reposAdded: { other: '{workspace} に {count} 個のリポジトリを追加しました' },
  openRepoFailed: 'リポジトリを開けませんでした',
  repoAdded: '{repo} を {workspace} に追加しました',
} satisfies Translation<typeof en>
