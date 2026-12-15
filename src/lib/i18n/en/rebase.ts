import type { Area } from '../types'

/**
 * The interactive rebase dialog (src/components/InteractiveRebase.svelte). The git rebase verbs
 * pick, reword, edit, squash, fixup and drop stay in English: the P R E S F D shortcuts use them.
 */
export default {
  hintPick: 'Keep the commit',
  hintReword: 'Keep the commit, change its message',
  hintEdit: 'Stop after this commit to amend it, then Continue',
  hintSquash: 'Combine into the commit above and edit the combined message',
  hintFixup: "Combine into the commit above, discard this commit's message",
  hintDrop: 'Remove the commit',
  /** {hash}: a short commit hash; {action}: the git verb squash or fixup */
  cantCombine: "{hash} can't be {action}: there is no kept commit above it to combine it into.",
  allDropped: 'All commits are dropped. Keep at least one.',
  /** {hash}: a short commit hash */
  emptyMessage: 'The message for {hash} is empty.',
  /** Dialog title; {from}: a short commit hash */
  title: 'Interactively Rebase from {from}',
  help: 'Oldest first: commits are applied from top to bottom. Squash and fixup combine a commit into the kept commit above it. Drag or Alt+↑/↓ to reorder; P R E S F D set the action.',
  dragToReorder: 'Drag to reorder',
  /** Tooltip; {hash}: short hash and {subject}: subject of the commit it is squashed into */
  squashedInto: 'Squashed into {hash} {subject}',
  /** Tooltip; {hash}: short hash and {subject}: subject of the commit it is fixed up into */
  fixedUpInto: 'Fixed up into {hash} {subject}',
  /** {hash}: short hash of the commit this one is combined into */
  intoHash: 'into {hash}',
  nothingToCombineInto: 'nothing to combine into',
  /** {upstream}: a remote branch name */
  alreadyPushedTo: 'Already pushed to {upstream}',
  /** Label on a commit that is already pushed (adjective) */
  pushed: 'pushed',
  rewordInCombined: 'The new message is set in the combined message below.',
  newCommitMessage: 'New commit message',
  /** {hash}: short hash of the kept commit; {count}: how many commits are combined into it; {hashes}: their short hashes */
  combinedFor: {
    one: 'Combined message for <code>{hash}</code> + {count} commit ({hashes})',
    other: 'Combined message for <code>{hash}</code> + {count} commits ({hashes})',
  },
  rebuildMessage: 'Rebuild it from the commit messages',
  /** Button: puts back the combined message built from the commit messages */
  reset: 'Reset',
  /** {upstream}: a remote branch name */
  allPushed: "These commits are already pushed to {upstream}. After rebasing you'll need to force push.",
  /** {upstream}: a remote branch name */
  somePushed: {
    one: "{count} of these commits are already pushed to {upstream}. After rebasing you'll need to force push.",
    other: "{count} of these commits are already pushed to {upstream}. After rebasing you'll need to force push.",
  },
  editStops: 'The rebase stops after each commit marked edit: amend it, then click Continue in the banner.',
  /** {count}: commits after the rebase; {now}: commits now */
  result: {
    one: 'Result: {count} commit (now {now}). Uncommitted changes are stashed and restored.',
    other: 'Result: {count} commits (now {now}). Uncommitted changes are stashed and restored.',
  },
  undoAll: 'Undo all changes to the list',
  startOver: 'Start Over',
  rebasing: 'Rebasing…',
  startRebasing: 'Start Rebasing',
} satisfies Area
