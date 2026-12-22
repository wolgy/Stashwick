import { invoke } from '@tauri-apps/api/core'
import { localize, localizeDeep } from './i18n'

// The types the backend sends and takes are generated from the Rust structs and enums by ts-rs
// (`cargo test` writes src/lib/bindings; CI fails when they are out of date): don't edit them here.
import type { Blame } from './bindings/Blame'
import type { BlameCommit } from './bindings/BlameCommit'
import type { BlameLine } from './bindings/BlameLine'
import type { BranchInfo } from './bindings/BranchInfo'
import type { BranchKind } from './bindings/BranchKind'
import type { BranchScope } from './bindings/BranchScope'
import type { BulkOutcome } from './bindings/BulkOutcome'
import type { BulkProgress } from './bindings/BulkProgress'
import type { BulkResult } from './bindings/BulkResult'
import type { CarryOutcome } from './bindings/CarryOutcome'
import type { ChangedFile } from './bindings/ChangedFile'
import type { AskpassPrompt } from './bindings/AskpassPrompt'
import type { LineHistory } from './bindings/LineHistory'
import type { CheckoutKind } from './bindings/CheckoutKind'
import type { CliInfo } from './bindings/CliInfo'
import type { FoundEditor } from './bindings/FoundEditor'
import type { TerminalChoices } from './bindings/TerminalChoices'
import type { CliInstalled } from './bindings/CliInstalled'
import type { Commit } from './bindings/Commit'
import type { CommitDetail } from './bindings/CommitDetail'
import type { ContainingBranches } from './bindings/ContainingBranches'
import type { CompareCommits } from './bindings/CompareCommits'
import type { CompareFiles } from './bindings/CompareFiles'
import type { CompareMode } from './bindings/CompareMode'
import type { ConflictSide } from './bindings/ConflictSide'
import type { ConflictVersions } from './bindings/ConflictVersions'
import type { DiffLine } from './bindings/DiffLine'
import type { ErrorCode } from './bindings/ErrorCode'
import type { FileDiff } from './bindings/FileDiff'
import type { FileStatus } from './bindings/FileStatus'
import type { FinishCheckouts } from './bindings/FinishCheckouts'
import type { FinishMethod } from './bindings/FinishMethod'
import type { FinishPlan } from './bindings/FinishPlan'
import type { FinishResult } from './bindings/FinishResult'
import type { Hunk } from './bindings/Hunk'
import type { Launch } from './bindings/Launch'
import type { LineMode } from './bindings/LineMode'
import type { LineSel } from './bindings/LineSel'
import type { LogOrder } from './bindings/LogOrder'
import type { LogQuery } from './bindings/LogQuery'
import type { PullGroup } from './bindings/PullGroup'
import type { PushDiagnosis } from './bindings/PushDiagnosis'
import type { RebaseAction } from './bindings/RebaseAction'
import type { RebaseCommit } from './bindings/RebaseCommit'
import type { RebaseStep } from './bindings/RebaseStep'
import type { RefKind } from './bindings/RefKind'
import type { RefLabel } from './bindings/RefLabel'
import type { Remote } from './bindings/Remote'
import type { RemoteCommit } from './bindings/RemoteCommit'
import type { RepoChanged } from './bindings/RepoChanged'
import type { RepoDetails } from './bindings/RepoDetails'
import type { RepoState } from './bindings/RepoState'
import type { RepoStatus } from './bindings/RepoStatus'
import type { RepoSummary } from './bindings/RepoSummary'
import type { IssueLinks } from './bindings/IssueLinks'
import type { MergeMethod } from './bindings/MergeMethod'
import type { PickOptions } from './bindings/PickOptions'
import type { PullRequestLink } from './bindings/PullRequestLink'
import type { ResetMode } from './bindings/ResetMode'
import type { SequencerAction } from './bindings/SequencerAction'
import type { SequencerOp } from './bindings/SequencerOp'
import type { StashAction } from './bindings/StashAction'
import type { StashContent } from './bindings/StashContent'
import type { StashEntry } from './bindings/StashEntry'
import type { StateKind } from './bindings/StateKind'
import type { WatchFailure } from './bindings/WatchFailure'
import type { Worktree } from './bindings/Worktree'
import type { WorktreeAction } from './bindings/WorktreeAction'
import type { WorktreeMode } from './bindings/WorktreeMode'
export type {
  Blame,
  BlameCommit,
  BlameLine,
  BranchInfo,
  BranchKind,
  BranchScope,
  BulkOutcome,
  BulkProgress,
  BulkResult,
  ChangedFile,
  CheckoutKind,
  CliInfo,
  FoundEditor,
  TerminalChoices,
  CliInstalled,
  Commit,
  CarryOutcome,
  CommitDetail,
  AskpassPrompt,
  LineHistory,
  ContainingBranches,
  CompareCommits,
  CompareFiles,
  CompareMode,
  ConflictSide,
  ConflictVersions,
  DiffLine,
  ErrorCode,
  FileDiff,
  FileStatus,
  FinishCheckouts,
  FinishMethod,
  FinishPlan,
  FinishResult,
  Hunk,
  Launch,
  LineMode,
  LineSel,
  LogOrder,
  LogQuery,
  PullGroup,
  PushDiagnosis,
  RebaseAction,
  RebaseCommit,
  RebaseStep,
  RefKind,
  RefLabel,
  Remote,
  RemoteCommit,
  RepoChanged,
  RepoDetails,
  RepoState,
  RepoStatus,
  RepoSummary,
  IssueLinks,
  MergeMethod,
  PickOptions,
  PullRequestLink,
  ResetMode,
  SequencerAction,
  SequencerOp,
  StashAction,
  StashContent,
  StashEntry,
  StateKind,
  WatchFailure,
  Worktree,
  WorktreeAction,
  WorktreeMode,
}

/** A diff that only shows a message (a conflicted file, an error). */
export const noteDiff = (note: string): FileDiff => ({
  header: [],
  hunks: [],
  binary: false,
  tooLarge: false,
  untracked: false,
  fingerprint: '',
  note,
  gaps: null,
  image: null,
})

/** A failed command: git's (or Stashwick's, in the current language) message, shown as is (`String(e)`), and its code. */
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

/** Run a backend command. Its messages for the user (in results and errors) come back in the current language (i18n `localize`). */
const call = <T>(cmd: string, args: Record<string, unknown> = {}) =>
  invoke<T>(cmd, args).then(localizeDeep, (e: unknown) => {
    throw e && typeof e === 'object' && 'message' in e
      ? new IpcError(localize(String(e.message)), (e as { code?: ErrorCode | null }).code ?? null)
      : e
  })

/** the `rev` of api.blame that annotates the index (the staged version of a file) */
export const INDEX_REV = ':'

export const api = {
  status: (repo: string) => call<RepoStatus>('status', { repo }),
  /** `known`: the fingerprint of the diff shown; when it is unchanged its images are not sent again.
   * `ignoreSpace` (here and below): leave out lines that differ only in whitespace; for reading, not staging */
  fileDiff: (
    repo: string,
    path: string,
    origPath: string | null,
    staged: boolean,
    untracked: boolean,
    known: string | null,
    ignoreSpace: boolean,
  ) => call<FileDiff>('file_diff', { repo, path, origPath, staged, untracked, known, ignoreSpace }),
  applyLines: (
    repo: string,
    path: string,
    origPath: string | null,
    mode: LineMode,
    fingerprint: string,
    sel: { hunk: number; line: number }[],
  ) => call<string>('apply_lines', { repo, path, origPath, mode, fingerprint, sel }),
  stage: (repo: string, paths: string[]) => call<string>('stage', { repo, paths }),
  unstage: (repo: string, paths: string[]) => call<string>('unstage', { repo, paths }),
  rollback: (repo: string, files: FileStatus[]) => call<string>('rollback', { repo, files }),
  commit: (repo: string, message: string, amend: boolean, signoff: boolean) => call<string>('commit', { repo, message, amend, signoff }),
  lastMessage: (repo: string) => call<string>('last_message', { repo }),
  /** the protected branch (a remote's main, master or default branch) that has `rev`, e.g. `origin/main`; null: none */
  protectedBranchOf: (repo: string, rev: string) => call<string | null>('protected_branch_of', { repo, rev }),
  /** gitignore lines for repo-relative paths: `/a/b` (file), `/a/b/` (dir) or `*.ext` (ext) */
  ignorePatterns: (paths: string[], kind: 'file' | 'dir' | 'ext') => call<string[]>('ignore_patterns', { paths, kind }),
  addToIgnore: (repo: string, patterns: string[], local: boolean) => call<string>('add_to_ignore', { repo, patterns, local }),
  log: (repo: string, query: LogQuery) => call<Commit[]>('log', { repo, query }),
  /** the row of commit `hash` in the Log for `query` (skip and limit aside), from 0; null: the query doesn't list it */
  logRow: (repo: string, query: LogQuery, hash: string) => call<number | null>('log_row', { repo, query, hash }),
  commitDetail: (repo: string, hash: string) => call<CommitDetail>('commit_detail', { repo, hash }),
  /** the local and remote branches whose history includes commit `hash` */
  /** subjects of the commits `to` has and `from` doesn't, oldest first */
  incomingSubjects: (repo: string, from: string, to: string) => call<string[]>('incoming_subjects', { repo, from, to }),
  containingBranches: (repo: string, hash: string) => call<ContainingBranches>('containing_branches', { repo, hash }),
  /** parents: the commit's parents when known (empty for a root commit), saves looking them up */
  commitFileDiff: (repo: string, hash: string, parents: string[] | null, path: string, origPath: string | null, ignoreSpace: boolean) =>
    call<FileDiff>('commit_file_diff', { repo, hash, parents, path, origPath, ignoreSpace }),
  /** the commits that changed lines start–end (1-based) of `path` at `rev` (null: the working tree), newest first */
  lineHistory: (repo: string, path: string, rev: string | null, start: number, end: number) =>
    call<LineHistory>('line_history', { repo, path, rev, start, end }),
  /**
   * rev null = the working tree, with uncommitted lines. slot: where the blame is shown; a newer
   * blame in the same slot cancels the one still running
   */
  blame: (repo: string, path: string, rev: string | null, slot: string) => call<Blame>('blame', { repo, path, rev, slot }),
  compareCommits: (repo: string, a: string, b: string | null) => call<CompareCommits>('compare_commits', { repo, a, b }),
  compareFiles: (repo: string, a: string, b: string | null, mode: CompareMode) => call<CompareFiles>('compare_files', { repo, a, b, mode }),
  /** one file's diff from base to b (null = working tree): CompareFiles.base and .b */
  compareFileDiff: (repo: string, base: string, b: string | null, path: string, origPath: string | null, ignoreSpace: boolean) =>
    call<FileDiff>('compare_file_diff', { repo, base, b, path, origPath, ignoreSpace }),
  branches: (repo: string) => call<BranchInfo[]>('branches', { repo }),
  remoteNames: (repo: string) => call<string[]>('remote_names', { repo }),
  remoteList: (repo: string) => call<Remote[]>('remote_list', { repo }),
  remoteAdd: (repo: string, name: string, url: string) => call<string>('remote_add', { repo, name, url }),
  remoteRename: (repo: string, old: string, newName: string) => call<string>('remote_rename', { repo, old, new: newName }),
  remoteRemove: (repo: string, name: string) => call<string>('remote_remove', { repo, name }),
  remoteSetUrl: (repo: string, name: string, url: string, push: boolean) => call<string>('remote_set_url', { repo, name, url, push }),
  checkout: (repo: string, name: string, kind: CheckoutKind) => call<string>('checkout', { repo, name, kind }),
  /** checkout after git refused it for uncommitted changes: stash them, check out, and with `carry` put them back */
  checkoutCarry: (repo: string, name: string, kind: CheckoutKind, carry: boolean) =>
    call<CarryOutcome>('checkout_carry', { repo, name, kind, carry }),
  createBranch: (repo: string, name: string, start: string, checkout: boolean) =>
    call<string>('create_branch', { repo, name, start, checkout }),
  deleteTag: (repo: string, name: string) => call<string>('delete_tag', { repo, name }),
  deleteBranch: (repo: string, name: string, kind: BranchScope, force: boolean) =>
    call<string>('delete_branch', { repo, name, kind, force }),
  renameBranch: (repo: string, old: string, newName: string) => call<string>('rename_branch', { repo, old, new: newName }),
  /** message: the squash commit's message */
  merge: (repo: string, rev: string, method: MergeMethod = 'merge', message = '') => call<string>('merge', { repo, rev, method, message }),
  rebase: (repo: string, onto: string) => call<string>('rebase', { repo, onto }),
  sequencer: (repo: string, op: SequencerOp, action: SequencerAction) => call<string>('sequencer', { repo, op, action }),
  cherryPick: (repo: string, hash: string, options?: PickOptions) => call<string>('cherry_pick', { repo, hash, options }),
  revert: (repo: string, hash: string, options?: PickOptions) => call<string>('revert', { repo, hash, options }),
  reset: (repo: string, hash: string, mode: ResetMode) => call<string>('reset', { repo, hash, mode }),
  squash: (repo: string, hashes: string[], message: string) => call<string>('squash', { repo, hashes, message }),
  reword: (repo: string, hash: string, message: string) => call<string>('reword', { repo, hash, message }),
  /** soft-reset HEAD (`hash`) to its parent: its changes stay staged */
  undoCommit: (repo: string, hash: string) => call<string>('undo_commit', { repo, hash }),
  /** fold the staged changes into `hash` (HEAD amended, older commits rebased) */
  fixupCommit: (repo: string, hash: string) => call<string>('fixup_commit', { repo, hash }),
  /** `git format-patch -1 --stdout` */
  commitPatch: (repo: string, hash: string) => call<string>('commit_patch', { repo, hash }),
  /** open the commit's page on the remote's hosting service in the browser */
  openCommitOnRemote: (repo: string, hash: string) => call<void>('open_commit_on_remote', { repo, hash }),
  /** Create Pull Request for local branch `branch`: the page, and whether it is pushed */
  pullRequestLink: (repo: string, branch: string) => call<PullRequestLink>('pull_request_link', { repo, branch }),
  /** where #123 / !123 in commit messages link to (the remote's hosting site) */
  issueLinks: (repo: string) => call<IssueLinks>('issue_links', { repo }),
  /** open an http(s) page in the browser */
  openUrl: (url: string) => call<void>('open_url', { url }),
  /** commits from `from` (inclusive) to HEAD, oldest first, for the interactive rebase dialog */
  rebasePlan: (repo: string, from: string) => call<RebaseCommit[]>('rebase_plan', { repo, from }),
  interactiveRebase: (repo: string, from: string, steps: RebaseStep[]) => call<string>('interactive_rebase', { repo, from, steps }),
  createTag: (repo: string, name: string, rev: string, message: string) => call<string>('create_tag', { repo, name, rev, message }),
  /** `cancel`: the id for cancelOp while it runs (fetch, push and pushTag take one; see op()) */
  pushTag: (repo: string, remote: string, name: string, cancel?: number) => call<string>('push_tag', { repo, remote, name, cancel }),
  deleteRemoteTag: (repo: string, remote: string, name: string) => call<string>('delete_remote_tag', { repo, remote, name }),
  fetch: (repo: string, cancel?: number) => call<string>('fetch', { repo, cancel }),
  pull: (repo: string, rebase: boolean) => call<string>('pull', { repo, rebase }),
  pullBranch: (repo: string, name: string, kind: BranchScope, rebase: boolean) => call<string>('pull_branch', { repo, name, kind, rebase }),
  /** `expected`: a force push, done only if the remote branch is still at this commit (PushDiagnosis.remoteTip) */
  push: (repo: string, branch: string | null, tags: boolean, expected: string | null = null, cancel?: number) =>
    call<string>('push', { repo, branch, tags, expected, cancel }),
  /** fetches the branch a push of `branch` (null = current) goes to and compares: why a push was
   * rejected, or what a force push would delete */
  pushDiagnosis: (repo: string, branch: string | null, cancel?: number) => call<PushDiagnosis>('push_diagnosis', { repo, branch, cancel }),
  stashList: (repo: string) => call<StashEntry[]>('stash_list', { repo }),
  /** hash: StashEntry.hash */
  stashContent: (repo: string, hash: string) => call<StashContent>('stash_content', { repo, hash }),
  /** one file of stashContent */
  stashFileDiff: (repo: string, hash: string, path: string, origPath: string | null, ignoreSpace: boolean) =>
    call<FileDiff>('stash_file_diff', { repo, hash, path, origPath, ignoreSpace }),
  stashPush: (repo: string, message: string, untracked: boolean) => call<string>('stash_push', { repo, message, untracked }),
  /** hash: StashEntry.hash (its stash@{n} may have shifted) */
  stashAction: (repo: string, action: StashAction, hash: string) => call<string>('stash_action', { repo, action, hash }),
  /** git stash branch: `name` at the stash's base, checked out, the stash applied and dropped */
  stashBranch: (repo: string, hash: string, name: string) => call<string>('stash_branch', { repo, hash, name }),
  conflictVersions: (repo: string, path: string) => call<ConflictVersions>('conflict_versions', { repo, path }),
  resolveConflict: (repo: string, path: string, content: string) => call<string>('resolve_conflict', { repo, path, content }),
  acceptSide: (repo: string, path: string, side: ConflictSide) => call<string>('accept_side', { repo, path, side }),
  worktreeList: (repo: string) => call<Worktree[]>('worktree_list', { repo }),
  worktreeAdd: (repo: string, path: string, mode: WorktreeMode, branch: string, start: string) =>
    call<string>('worktree_add', { repo, path, mode, branch, start }),
  /** copy the ignored files of checkout `repo` that match `patterns` into worktree `dest`; how many were copied */
  copyIgnored: (repo: string, dest: string, patterns: string[]) => call<number>('copy_ignored', { repo, dest, patterns }),
  worktreeAction: (repo: string, action: WorktreeAction, path: string, arg = '') =>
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
  /** let git save its index (stat data, fsmonitor token, untracked cache); see git::save_index */
  saveIndex: (path: string) => call<null>('save_index', { path }),
  repoDetails: (paths: string[]) => call<RepoDetails[]>('repo_details', { paths }),
  /** watch exactly these paths for changes (empty = stop); returns the ones that can't be watched */
  watchRepos: (paths: string[]) => call<WatchFailure[]>('watch_repos', { paths }),
  /** Fetch All: `git fetch --all --prune` in each repo, 4 at a time; emits `bulk-progress` with `run` */
  fetchRepos: (run: number, paths: string[]) => call<BulkResult[]>('fetch_repos', { run, paths }),
  /** auto fetch: like fetchRepos for one repository, but asks for no sign-in and gives way to other operations (`skipped`) */
  autoFetch: (repo: string) => call<BulkResult>('auto_fetch', { repo }),
  /** Pull All: per group fetch once, then fast-forward only where safe; emits `bulk-progress` with `run` */
  pullRepos: (run: number, groups: PullGroup[]) => call<BulkResult[]>('pull_repos', { run, groups }),
  /** stop the running fetch, push, Fetch All or Pull All `id` (its `cancel` or `run`): a fetch or push
   * fails with the code 'cancelled', Fetch All / Pull All return the repositories left as skipped;
   * false when it already ended */
  cancelOp: (id: number) => call<boolean>('cancel_op', { id }),
  scanRepos: (dir: string, depth: number) => call<string[]>('scan_repos', { dir, depth }),
  /** the paths that are existing folders */
  existingDirs: (paths: string[]) => call<string[]>('existing_dirs', { paths }),
  /** whether `path` (relative to `root`) is in the working tree */
  pathExists: (root: string, path: string) => call<boolean>('path_exists', { root, path }),
  /** each file's content root (folder relative to `root`, '' = the root), see Copy Path/Reference */
  contentRoots: (root: string, paths: string[]) => call<string[]>('content_roots', { root, paths }),
  cloneDirName: (url: string) => call<string>('clone_dir_name', { url }),
  cloneRepo: (parent: string, url: string, name: string) => call<string>('clone_repo', { parent, url, name }),
  initRepo: (path: string, nested: boolean) => call<string>('init_repo', { path, nested }),
  setGitPath: (path: string) => call<void>('set_git_path', { path }),
  /** the chosen base branches (Config.baseBranches) after a change; loadConfig gives the backend the saved ones */
  setBaseBranches: (bases: Record<string, string>) => call<void>('set_base_branches', { bases }),
  /** the user's answer to a sign-in prompt (the askpass event); null: cancelled */
  askpassReply: (id: number, answer: string | null) => call<boolean>('askpass_reply', { id, answer }),
  gitVersion: () => call<string>('git_version'),
  /** the editors installed, with the editor command for each */
  findEditors: () => call<FoundEditor[]>('find_editors'),
  /** the editor command for a program picked with Browse… (an app on macOS) */
  editorCommandFor: (path: string) => call<string>('editor_command_for', { path }),
  openInEditor: (command: string, args: string[], cwd: string) => call<void>('open_in_editor', { command, args, cwd }),
  /** the terminals for Settings: the system's and the others installed (and `chosen`, the setting's value, even if not) */
  terminalChoices: (chosen: string) => call<TerminalChoices>('terminal_choices', { chosen }),
  /** `terminal`, `command`: the settings (see terminals.rs) */
  openInTerminal: (terminal: string, command: string, dir: string) => call<void>('open_in_terminal', { terminal, command, dir }),
  loadConfig: () => call<unknown>('load_config'),
  saveConfig: (config: unknown) => call<void>('save_config', { config }),
  /** repositories asked for on the command line since the last call (also announced by `cli-open`) */
  takeLaunches: () => call<Launch[]>('take_launches'),
  cliInfo: () => call<CliInfo>('cli_info'),
  /** macOS: write the `stashwick` script into a folder on PATH */
  installCli: () => call<CliInstalled>('install_cli'),
}
