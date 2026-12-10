import { invoke } from '@tauri-apps/api/core'

export interface FileStatus {
  path: string
  origPath: string | null
  index: string
  worktree: string
  conflict: boolean
  untracked: boolean
  /** the name isn't valid UTF-8 (Linux): `path` isn't the real name, so git can't be asked about it */
  badName: boolean
}
export interface RepoState {
  kind: '' | 'merging' | 'rebasing' | 'cherry-picking' | 'reverting'
  detail: string | null
  oursLabel: string
  theirsLabel: string
}
export interface RepoStatus {
  branch: string | null
  head: string | null
  upstream: string | null
  ahead: number
  behind: number
  files: FileStatus[]
  state: RepoState
}
export interface RepoSummary {
  path: string
  branch: string | null
  /** the current branch's upstream, e.g. origin/main */
  upstream: string | null
  ahead: number
  behind: number
  changes: number
  conflicts: number
  state: string
  error: string | null
  linked: boolean
  /** for a linked worktree: path of the main working tree */
  main: string | null
  /** unix time of the last commit / checkout / pull in this repo or its worktrees */
  lastActivity: number
  /** for a main checkout: its linked worktrees */
  worktrees: Worktree[]
}
/** what Fetch All / Pull All did in one repository or worktree */
export interface BulkResult {
  path: string
  outcome: 'fetched' | 'updated' | 'up-to-date' | 'skipped' | 'error'
  /** git's output, or why it was skipped or failed */
  message: string
}
/** the `bulk-progress` event, sent as each repository of a Fetch All / Pull All finishes */
export interface BulkProgress {
  run: number
  done: number
  total: number
  path: string
}
/** the `repo-changed` event: a watched repository or worktree changed on disk */
export interface RepoChanged {
  path: string
  /** HEAD or refs moved (commit, checkout, fetch…), not only files */
  refs: boolean
}
/** a repository or worktree that can't be watched (also the `watch-failed` event); it is polled instead */
export interface WatchFailure {
  path: string
  error: string
}
/** `stashwick <path>` (see cli.rs): the checkout to open and, for a linked worktree, its main working tree; or why not */
export interface Launch {
  path: string | null
  main: string | null
  error: string | null
}
export interface CliInfo {
  os: 'macos' | 'linux' | 'windows' | string
  /** this app's executable */
  exe: string
  /** the AppImage file when running from one */
  appimage: string | null
}
/** Install Command Line Tool: the script written, whether its folder is on the shell's PATH (null = unknown), or the command to link it */
export interface CliInstalled {
  path: string
  onPath: boolean | null
  command: string | null
}
/** Pull All: fetch `repo` once, then fast-forward it and each of `worktrees` */
export interface PullGroup {
  repo: string
  worktrees: string[]
}
/** workspace overview columns */
export interface RepoDetails {
  path: string
  /** committer time of HEAD (0 = no commits) */
  lastCommit: number
  /** branch to compare work against: the remote's default branch, else main/master */
  base: string | null
}
export interface DiffLine {
  kind: ' ' | '+' | '-' | '\\'
  text: string
  oldNo: number | null
  newNo: number | null
}
export interface Hunk {
  header: string
  oldStart: number
  oldCount: number
  newStart: number
  newCount: number
  lines: DiffLine[]
}
export interface FileDiff {
  header: string[]
  hunks: Hunk[]
  binary: boolean
  tooLarge: boolean
  untracked: boolean
  fingerprint: string
  note: string | null
}
/** A diff that only shows a message (a conflicted file, an error). */
export const noteDiff = (note: string): FileDiff => ({ header: [], hunks: [], binary: false, tooLarge: false, untracked: false, fingerprint: '', note })
export interface RefLabel {
  name: string
  kind: 'head' | 'local' | 'remote' | 'tag'
  current: boolean
}
export interface Commit {
  hash: string
  parents: string[]
  author: string
  time: number
  subject: string
  refs: RefLabel[]
  /** reachable from main/master or a remote's default branch (local or remote); false unless LogQuery.inMain */
  inMain: boolean
}
export interface ChangedFile {
  status: string
  path: string
  origPath: string | null
  /** compare only: identifies this file's change (both sides' mode and blob); see the viewed marks */
  fingerprint?: string
}
export interface CommitDetail {
  hash: string
  parents: string[]
  author: string
  email: string
  authorTime: number
  committer: string
  committerEmail: string
  commitTime: number
  message: string
  files: ChangedFile[]
}
export interface BlameCommit {
  /** all zeros for lines not committed yet */
  hash: string
  author: string
  email: string
  time: number
  summary: string
  /** the file's path in this commit (differs after a rename) */
  path: string
  /** parent commit and the file's path there (Annotate Previous Revision) */
  previous: string | null
  previousPath: string | null
  uncommitted: boolean
}
export interface BlameLine {
  /** index into Blame.commits */
  commit: number
  /** line number in that commit's version of the file */
  orig: number
  /** first of a run of consecutive lines from the same commit */
  first: boolean
  text: string
}
export interface Blame {
  commits: BlameCommit[]
  lines: BlameLine[]
  /** lines in the whole file; more than lines.length when truncated */
  totalLines: number
  truncated: boolean
  binary: boolean
  /** shown instead of the lines (binary, too large…) */
  note: string | null
}
/**
 * Compare A with B (B null = the working tree). "merge-base": what B adds since it forked from A
 * (`git diff A...B`); "direct": the two trees (`git diff A B`).
 */
export type CompareMode = 'merge-base' | 'direct'
export interface CompareCommits {
  /** resolved hashes; b is HEAD when B is the working tree */
  a: string
  b: string
  mergeBase: string | null
  /** commits in B not in A, and in A not in B (newest first, capped at 1000: see more*) */
  onlyB: Commit[]
  onlyA: Commit[]
  moreB: boolean
  moreA: boolean
}
export interface CompareFiles {
  /** resolved hashes (b null = working tree); compareFileDiff takes base and b */
  a: string
  b: string | null
  /** old side of the diff: the merge base, or A in direct mode */
  base: string
  mergeBase: string | null
  /** mode actually used: 'direct' when there is no common ancestor */
  mode: CompareMode
  note: string | null
  /** status '?' = untracked file (working tree only) */
  files: ChangedFile[]
}
export interface BranchInfo {
  name: string
  full: string
  /** 'stash': refs/stash, kept out of app.branches (its hash is part of the refs key) */
  kind: 'local' | 'remote' | 'tag' | 'stash'
  hash: string
  upstream: string | null
  /** a remote-tracking branch's remote (remote names may contain '/') */
  remote: string | null
  ahead: number
  behind: number
  gone: boolean
  current: boolean
  /** the creator date: tagger date (annotated tag) or commit date */
  time: number
  worktree: string | null
  /** tags only: an annotated tag (absent = lightweight) */
  annotated?: boolean
  /** tags only: tag message subject (annotated) or commit subject (lightweight) */
  subject?: string
}
export interface Worktree {
  path: string
  head: string | null
  branch: string | null
  bare: boolean
  detached: boolean
  main: boolean
  current: boolean
  locked: string | null
  prunable: string | null
}
export interface Remote {
  name: string
  /** fetch URL(s); also used for push when there is no push URL */
  urls: string[]
  /** explicit push URL(s); empty = push to the fetch URL */
  pushUrls: string[]
}
export type WorktreeMode = 'new' | 'existing' | 'remote' | 'detached'
/** the values the backend's `match` arms accept (git.rs) */
export type ResetMode = 'soft' | 'mixed' | 'keep' | 'hard'
export type SequencerOp = 'merge' | 'rebase' | 'cherry-pick' | 'revert'
export type SequencerAction = 'continue' | 'abort' | 'skip'
export type StashAction = 'pop' | 'apply' | 'drop'
/** Finish Worktree: how the worktree's branch lands on the target */
export type FinishMethod = 'merge' | 'squash' | 'rebase'
/** what Finish Worktree found for a linked worktree and a target branch */
export interface FinishPlan {
  worktree: string
  /** the main working tree (null for a bare repository) */
  main: string | null
  /** the worktree's branch (null when detached) */
  branch: string | null
  /** default target: the local branch of the base branch */
  base: string | null
  /** the target the rest is about */
  target: string | null
  /** local branch names */
  branches: string[]
  /** the worktree that has the target checked out */
  targetCheckout: string | null
  /** the main worktree's branch, when the target isn't checked out anywhere */
  mainBranch: string | null
  /** commits on the branch the target doesn't have, and the other way round */
  ahead: number
  behind: number
  /** subjects of the `ahead` commits, oldest first */
  subjects: string[]
  /** uncommitted or untracked files in the worktree */
  dirty: boolean
  locked: boolean
  /** why the worktree can't be finished now */
  problems: string[]
  /** why it can't go into this target now */
  targetProblems: string[]
  /** target not checked out anywhere: why the main worktree can't check it out (for a merge commit or squash) */
  mainProblem: string | null
  /** per method: finishing checks the target out in the main worktree first (it isn't checked out anywhere) */
  mainCheckout: { merge: boolean; mergeNoFf: boolean; squash: boolean; rebase: boolean }
}
export interface FinishResult {
  /** each git command run, where, and its output */
  log: string
  /** the checkout left mid-merge / mid-rebase; nothing else was done */
  stopped: string | null
  /** the worktree that has the target checked out now (null: only the ref moved) */
  checkout: string | null
}
export interface StashEntry {
  ref: string
  time: number
  message: string
}
export interface ConflictVersions {
  base: string | null
  ours: string | null
  theirs: string | null
  working: string | null
  binary: boolean
  oursLabel: string
  theirsLabel: string
}
export interface RebaseCommit {
  hash: string
  author: string
  time: number
  subject: string
  /** full message */
  message: string
}
export type RebaseAction = 'pick' | 'reword' | 'edit' | 'squash' | 'fixup' | 'drop'
/** one row of the todo list; `message`: the final message of the group it starts (reword / squash) */
export interface RebaseStep {
  hash: string
  action: RebaseAction
  message: string | null
}

export interface LogQuery {
  branch?: string | null
  author?: string | null
  text?: string | null
  path?: string | null
  skip: number
  /** at most this many commits; 0 = all of them */
  limit: number
  /** fill Commit.inMain (two more git calls; only the Log's graph uses it) */
  inMain?: boolean
}

/** Codes the backend gives the errors the UI offers something for (lib.rs, error_code). */
export type ErrorCode = 'branch-not-merged' | 'worktree-dirty' | 'inside-repository'

/** A failed command: git's (or Stashwick's) message, shown as is (`String(e)`), and its code. */
export class IpcError extends Error {
  code: ErrorCode | null
  constructor(message: string, code: ErrorCode | null) {
    super(message)
    this.code = code
  }
  override toString() {
    return this.message
  }
}

const call = <T>(cmd: string, args: Record<string, unknown> = {}) =>
  invoke<T>(cmd, args).catch((e: unknown) => {
    throw e && typeof e === 'object' && 'message' in e ? new IpcError(String(e.message), ((e as { code?: ErrorCode | null }).code ?? null)) : e
  })

export const api = {
  status: (repo: string) => call<RepoStatus>('status', { repo }),
  fileDiff: (repo: string, path: string, origPath: string | null, staged: boolean, untracked: boolean) =>
    call<FileDiff>('file_diff', { repo, path, origPath, staged, untracked }),
  applyLines: (
    repo: string,
    path: string,
    origPath: string | null,
    mode: 'stage' | 'unstage' | 'discard',
    fingerprint: string,
    sel: { hunk: number; line: number }[],
  ) => call<string>('apply_lines', { repo, path, origPath, mode, fingerprint, sel }),
  stage: (repo: string, paths: string[]) => call<string>('stage', { repo, paths }),
  unstage: (repo: string, paths: string[]) => call<string>('unstage', { repo, paths }),
  rollback: (repo: string, files: FileStatus[]) => call<string>('rollback', { repo, files }),
  commit: (repo: string, message: string, amend: boolean, signoff: boolean) =>
    call<string>('commit', { repo, message, amend, signoff }),
  lastMessage: (repo: string) => call<string>('last_message', { repo }),
  /** gitignore lines for repo-relative paths: `/a/b` (file), `/a/b/` (dir) or `*.ext` (ext) */
  ignorePatterns: (paths: string[], kind: 'file' | 'dir' | 'ext') => call<string[]>('ignore_patterns', { paths, kind }),
  addToIgnore: (repo: string, patterns: string[], local: boolean) => call<string>('add_to_ignore', { repo, patterns, local }),
  log: (repo: string, query: LogQuery) => call<Commit[]>('log', { repo, query }),
  commitDetail: (repo: string, hash: string) => call<CommitDetail>('commit_detail', { repo, hash }),
  /** parents: the commit's parents when known (empty for a root commit), saves looking them up */
  commitFileDiff: (repo: string, hash: string, parents: string[] | null, path: string, origPath: string | null) =>
    call<FileDiff>('commit_file_diff', { repo, hash, parents, path, origPath }),
  /** rev null = the working tree, with uncommitted lines */
  blame: (repo: string, path: string, rev: string | null) => call<Blame>('blame', { repo, path, rev }),
  compareCommits: (repo: string, a: string, b: string | null) => call<CompareCommits>('compare_commits', { repo, a, b }),
  compareFiles: (repo: string, a: string, b: string | null, mode: CompareMode) => call<CompareFiles>('compare_files', { repo, a, b, mode }),
  /** one file's diff from base to b (null = working tree): CompareFiles.base and .b */
  compareFileDiff: (repo: string, base: string, b: string | null, path: string, origPath: string | null) =>
    call<FileDiff>('compare_file_diff', { repo, base, b, path, origPath }),
  branches: (repo: string) => call<BranchInfo[]>('branches', { repo }),
  remoteNames: (repo: string) => call<string[]>('remote_names', { repo }),
  remoteList: (repo: string) => call<Remote[]>('remote_list', { repo }),
  remoteAdd: (repo: string, name: string, url: string) => call<string>('remote_add', { repo, name, url }),
  remoteRename: (repo: string, old: string, newName: string) => call<string>('remote_rename', { repo, old, new: newName }),
  remoteRemove: (repo: string, name: string) => call<string>('remote_remove', { repo, name }),
  remoteSetUrl: (repo: string, name: string, url: string, push: boolean) => call<string>('remote_set_url', { repo, name, url, push }),
  checkout: (repo: string, name: string, kind: BranchInfo['kind'] | 'commit') => call<string>('checkout', { repo, name, kind }),
  createBranch: (repo: string, name: string, start: string, checkout: boolean) =>
    call<string>('create_branch', { repo, name, start, checkout }),
  deleteTag: (repo: string, name: string) => call<string>('delete_tag', { repo, name }),
  deleteBranch: (repo: string, name: string, kind: 'local' | 'remote', force: boolean) =>
    call<string>('delete_branch', { repo, name, kind, force }),
  renameBranch: (repo: string, old: string, newName: string) => call<string>('rename_branch', { repo, old, new: newName }),
  merge: (repo: string, rev: string) => call<string>('merge', { repo, rev }),
  rebase: (repo: string, onto: string) => call<string>('rebase', { repo, onto }),
  sequencer: (repo: string, op: SequencerOp, action: SequencerAction) => call<string>('sequencer', { repo, op, action }),
  cherryPick: (repo: string, hash: string) => call<string>('cherry_pick', { repo, hash }),
  revert: (repo: string, hash: string) => call<string>('revert', { repo, hash }),
  reset: (repo: string, hash: string, mode: ResetMode) => call<string>('reset', { repo, hash, mode }),
  squash: (repo: string, hashes: string[], message: string) => call<string>('squash', { repo, hashes, message }),
  reword: (repo: string, hash: string, message: string) => call<string>('reword', { repo, hash, message }),
  /** commits from `from` (inclusive) to HEAD, oldest first, for the interactive rebase dialog */
  rebasePlan: (repo: string, from: string) => call<RebaseCommit[]>('rebase_plan', { repo, from }),
  interactiveRebase: (repo: string, from: string, steps: RebaseStep[]) => call<string>('interactive_rebase', { repo, from, steps }),
  createTag: (repo: string, name: string, rev: string, message: string) =>
    call<string>('create_tag', { repo, name, rev, message }),
  pushTag: (repo: string, remote: string, name: string) => call<string>('push_tag', { repo, remote, name }),
  deleteRemoteTag: (repo: string, remote: string, name: string) => call<string>('delete_remote_tag', { repo, remote, name }),
  fetch: (repo: string) => call<string>('fetch', { repo }),
  pull: (repo: string, rebase: boolean) => call<string>('pull', { repo, rebase }),
  pullBranch: (repo: string, name: string, kind: 'local' | 'remote', rebase: boolean) =>
    call<string>('pull_branch', { repo, name, kind, rebase }),
  push: (repo: string, branch: string | null, force: boolean, tags: boolean) =>
    call<string>('push', { repo, branch, force, tags }),
  stashList: (repo: string) => call<StashEntry[]>('stash_list', { repo }),
  stashPush: (repo: string, message: string, untracked: boolean) => call<string>('stash_push', { repo, message, untracked }),
  stashAction: (repo: string, action: StashAction, stash: string) => call<string>('stash_action', { repo, action, stash }),
  conflictVersions: (repo: string, path: string) => call<ConflictVersions>('conflict_versions', { repo, path }),
  resolveConflict: (repo: string, path: string, content: string) => call<string>('resolve_conflict', { repo, path, content }),
  acceptSide: (repo: string, path: string, side: 'ours' | 'theirs') => call<string>('accept_side', { repo, path, side }),
  worktreeList: (repo: string) => call<Worktree[]>('worktree_list', { repo }),
  worktreeAdd: (repo: string, path: string, mode: WorktreeMode, branch: string, start: string) =>
    call<string>('worktree_add', { repo, path, mode, branch, start }),
  worktreeAction: (repo: string, action: 'remove' | 'force-remove' | 'lock' | 'unlock' | 'move' | 'prune', path: string, arg = '') =>
    call<string>('worktree_action', { repo, action, path, arg }),
  /** Finish Worktree: `repo` is the linked worktree; target null = its base branch */
  finishPlan: (repo: string, target: string | null) => call<FinishPlan>('finish_plan', { repo, target }),
  finishWorktree: (repo: string, target: string, method: FinishMethod, noFf: boolean, message: string) =>
    call<FinishResult>('finish_worktree', { repo, target, method, noFf, message }),
  /** delete the finished branch: it must be merged into `target`, unless `squashed` (then -D) */
  finishDeleteBranch: (repo: string, branch: string, target: string, squashed: boolean) =>
    call<string>('finish_delete_branch', { repo, branch, target, squashed }),
  openRepo: (path: string) => call<string>('open_repo', { path }),
  summaries: (paths: string[]) => call<RepoSummary[]>('summaries', { paths }),
  repoDetails: (paths: string[]) => call<RepoDetails[]>('repo_details', { paths }),
  /** watch exactly these paths for changes (empty = stop); returns the ones that can't be watched */
  watchRepos: (paths: string[]) => call<WatchFailure[]>('watch_repos', { paths }),
  /** Fetch All: `git fetch --all --prune` in each repo, 4 at a time; emits `bulk-progress` with `run` */
  fetchRepos: (run: number, paths: string[]) => call<BulkResult[]>('fetch_repos', { run, paths }),
  /** Pull All: per group fetch once, then fast-forward only where safe; emits `bulk-progress` with `run` */
  pullRepos: (run: number, groups: PullGroup[]) => call<BulkResult[]>('pull_repos', { run, groups }),
  scanRepos: (dir: string, depth: number) => call<string[]>('scan_repos', { dir, depth }),
  /** the paths that are existing folders */
  existingDirs: (paths: string[]) => call<string[]>('existing_dirs', { paths }),
  cloneDirName: (url: string) => call<string>('clone_dir_name', { url }),
  cloneRepo: (parent: string, url: string, name: string) => call<string>('clone_repo', { parent, url, name }),
  initRepo: (path: string, nested: boolean) => call<string>('init_repo', { path, nested }),
  setGitPath: (path: string) => call<void>('set_git_path', { path }),
  gitVersion: () => call<string>('git_version'),
  openInEditor: (command: string, args: string[], cwd: string) => call<void>('open_in_editor', { command, args, cwd }),
  loadConfig: () => call<unknown>('load_config'),
  saveConfig: (config: unknown) => call<void>('save_config', { config }),
  /** repositories asked for on the command line since the last call (also announced by `cli-open`) */
  takeLaunches: () => call<Launch[]>('take_launches'),
  cliInfo: () => call<CliInfo>('cli_info'),
  /** macOS: write the `stashwick` script into a folder on PATH */
  installCli: () => call<CliInstalled>('install_cli'),
}
