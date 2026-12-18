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
  signInTitle: 'サインイン',
  signInMessage: '続行するには Git への回答が必要です:',
  signInSecret: 'パスワード、トークンまたはパスフレーズ',
  signInText: '回答',
  signIn: 'サインイン',
  signInHostTitle: '不明なホスト',
  signInHostMessage: 'このホストへの最初の接続です。接続する前にフィンガープリントを確認してください。承認すると known hosts に追加されます。',
  signInConnect: '接続',
  reposAdded: { other: '{workspace} に {count} 個のリポジトリを追加しました' },
  openRepoFailed: 'リポジトリを開けませんでした',
  repoAdded: '{repo} を {workspace} に追加しました',
} satisfies Translation<typeof en>
