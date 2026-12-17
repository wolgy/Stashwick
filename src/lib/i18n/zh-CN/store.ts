import type en from '../en/store'
import type { Translation } from '../types'

export default {
  loadConfigFailed: '无法加载配置：{error}',
  copied: '已复制 {name}',
  copyFailed: '无法复制 {name}',
  copyToast: '复制消息',
  toastCopied: '已复制',
  copyToastFailed: '无法复制消息',
  notWatching: '未监视 {repo} 的更改，改为每隔几秒检查一次',
  opFailed: '{title} 失败：\n{error}',
  reposAdded: { other: '已将 {count} 个仓库添加到 {workspace}' },
  openRepoFailed: '无法打开仓库',
  repoAdded: '已将 {repo} 添加到 {workspace}',
} satisfies Translation<typeof en>
