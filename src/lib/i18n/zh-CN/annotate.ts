import type en from '../en/annotate'
import type { Translation } from '../types'

export default {
  notCommittedYet: '尚未提交',
  notCommittedYetTip: '尚未提交（工作树）',
  asPath: '原名 {path}',
  clickForDetails: '单击查看详情 · 双击在日志中显示',
  showInLog: '在日志中显示',
  annotatePrevious: '注解上一版本',
  copyRevision: '复制修订号',
  copySubject: '复制标题',
  backTip: '返回较新的版本',
  back: '返回',
  atRev: '位于 {rev}',
  workingTree: '工作树',
  lineCount: { other: '{n} 行' },
  commitCount: { other: '{n} 个提交' },
  firstAnnotated: { other: '已注解前 {n} 行' },
  annotating: '正在注解…',
  openInEditor: '在编辑器中打开',
  emptyFile: '空文件',
  workingTreeChanges: '— 工作树中的更改',
  annotatePreviousTip: '注解 {path} 在 {rev} 时的版本',
  noEarlierRevision: '没有更早的版本',
  copyHash: '复制哈希',
  hideDetails: '隐藏详情',
} satisfies Translation<typeof en>
