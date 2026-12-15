import type { Area } from '../types'

/** The Compare tab (src/components/CompareView.svelte). */
export default {
  // notes above the lists; `{a}` and `{b}` are the compared revisions (branch names, HEAD…)
  sameCommit: '{a} and {b} point to the same commit ({hash}): there is nothing to compare.',
  alreadyContained: '{b} is already contained in {a}, so it adds nothing since the merge base. Switch to Direct diff to see how the two differ.',
  /** `{branch}` is the checked-out branch, `{remote}` its remote counterpart (e.g. origin/main) */
  ownBaseRemote: "{branch} is the base branch itself: this shows what it has that {remote} doesn't (unpushed commits) and its uncommitted changes.",
  ownBaseLocal: '{branch} is the base branch itself: this shows only its uncommitted changes.',

  changedFiles: 'Changed files',
  changesSinceMergeBase: 'Changes since merge base {hash}',
  changedFilesDirect: 'Changed files (direct diff)',

  // commit menu
  showInLog: 'Show in Log',
  copyRevisionNumber: 'Copy Revision Number',
  copySubject: 'Copy Subject',

  // viewed marks (n / p keys)
  allViewed: 'All files are viewed',
  noUnviewedAfter: 'No unviewed file after this one',
  noUnviewedBefore: 'No unviewed file before this one',

  // file menu
  showDiff: 'Show Diff',
  /** `{rev}` is a revision (branch name, hash) */
  annotateAt: 'Annotate at {rev}',
  annotate: 'Annotate',
  showHistory: 'Show History',
  copyPath: 'Copy Path',

  // header bar (A and B are the two sides of the comparison)
  workingTreeOnlyB: 'The working tree can only be B',
  swap: 'Swap A and B',
  mergeBaseMode: 'Changes since merge base',
  mergeBaseModeTitle: 'What B adds since it forked from A (git diff A...B): for reviewing a branch',
  directMode: 'Direct diff',
  directModeTitle: 'Everything that differs between A and B (git diff A B)',
  comparing: 'Comparing…',
  /** label before the merge base's short hash */
  mergeBase: 'merge base',
  mergeBaseTitle: 'Merge base (common ancestor) of A and B: {hash}',
  review: 'Review',
  reviewTitle: "Review Changes: the base branch (A) against this checkout's working tree (B), since the merge base",

  // commit lists; `{inRef}` has the commits, `{notRef}` doesn't
  commitsOnlyIn: 'In {inRef}, not {notRef}',
  commitsOnlyInTitle: 'Commits in {inRef} that are not in {notRef}',
  noCommits: 'No commits',
  clickToShowInLog: 'Click to show in the Log',
  /** `{n}` is `{count}` formatted for display */
  onlyNewest: { one: 'Only the newest {n} commit is listed.', other: 'Only the newest {n} commits are listed.' },
  sameCommitEmpty: 'Same commit',
  noDifferences: 'No differences',
} satisfies Area
