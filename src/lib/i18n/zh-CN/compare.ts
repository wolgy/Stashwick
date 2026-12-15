import type en from '../en/compare'
import type { Translation } from '../types'

export default {
  sameCommit: '{a} 和 {b} 指向同一个提交（{hash}），没有可比较的内容。',
  alreadyContained: '{b} 已包含在 {a} 中，因此自合并基点以来没有新增内容。切换到“直接差异”可查看两者的不同之处。',
  ownBaseRemote: '{branch} 本身就是基准分支：这里显示它有而 {remote} 没有的内容（未推送的提交）以及它的未提交更改。',
  ownBaseLocal: '{branch} 本身就是基准分支：这里只显示它的未提交更改。',

  changedFiles: '已更改的文件',
  changesSinceMergeBase: '自合并基点 {hash} 以来的更改',
  changedFilesDirect: '已更改的文件（直接差异）',

  showInLog: '在日志中显示',
  copyRevisionNumber: '复制修订号',
  copySubject: '复制标题',

  allViewed: '所有文件均已查看',
  noUnviewedAfter: '此文件之后没有未查看的文件',
  noUnviewedBefore: '此文件之前没有未查看的文件',

  showDiff: '显示差异',
  annotateAt: '注解 {rev} 时的版本',
  annotate: '注解',
  showHistory: '显示历史',
  copyPath: '复制路径',

  workingTreeOnlyB: '工作树只能作为 B',
  swap: '交换 A 和 B',
  mergeBaseMode: '自合并基点以来的更改',
  mergeBaseModeTitle: 'B 自从 A 分叉以来新增的内容 (git diff A...B)：用于审查分支',
  directMode: '直接差异',
  directModeTitle: 'A 与 B 之间的所有不同 (git diff A B)',
  comparing: '正在比较…',
  mergeBase: '合并基点',
  mergeBaseTitle: 'A 和 B 的合并基点（共同祖先）：{hash}',
  review: '审查',
  reviewTitle: '审查更改：自合并基点以来，基准分支 (A) 与此检出的工作树 (B) 的对比',

  commitsOnlyIn: '在 {inRef} 中，不在 {notRef} 中',
  commitsOnlyInTitle: '在 {inRef} 中但不在 {notRef} 中的提交',
  noCommits: '没有提交',
  clickToShowInLog: '点击在日志中显示',
  onlyNewest: { other: '仅列出最新的 {n} 个提交。' },
  sameCommitEmpty: '同一个提交',
  noDifferences: '没有差异',
} satisfies Translation<typeof en>
