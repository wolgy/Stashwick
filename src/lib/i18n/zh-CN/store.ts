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
  signInTitle: '登录',
  signInMessage: 'Git 需要你回答才能继续：',
  signInSecret: '密码、令牌或口令',
  signInText: '回答',
  signIn: '登录',
  signInHostTitle: '未知主机',
  signInHostMessage: '这是第一次连接此主机。连接前请核对它的指纹：接受后，它会被加入你的已知主机列表。',
  signInConnect: '连接',
  gitTooOld:
    'Stashwick 需要 Git {min} 或更高版本，当前使用的 Git 是 {version}：工作树不会列出。请安装更新的 Git，或在“设置 → Git 可执行文件”中选择一个。',
  reposAdded: { other: '已将 {count} 个仓库添加到 {workspace}' },
  openRepoFailed: '无法打开仓库',
  repoAdded: '已将 {repo} 添加到 {workspace}',
} satisfies Translation<typeof en>
