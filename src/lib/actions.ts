import { open } from '@tauri-apps/plugin-dialog'
import {
  api,
  type BlameCommit,
  type BranchInfo,
  type BranchScope,
  type CheckoutKind,
  type Commit,
  type CompareMode,
  type MergeMethod,
  type PickOptions,
  type RebaseStep,
  type Remote,
  type ResetMode,
  type SequencerAction,
} from './api'
import {
  app,
  op,
  opOutcome,
  dialog,
  confirm,
  promptText,
  repo,
  toast,
  openWorktree,
  saveConfig,
  addRepoPaths,
  workspace,
  openCompare,
  refreshAll,
  stateOp,
  logFilter,
  copyName,
  type Field,
} from './store.svelte'
import { t } from './i18n'
import { samePath, joinPath, parentDir, repoName, splitPath } from './paths'
import { splitRemote, short, deletableUpstream } from './ui'
import { repoConfigKey, trackerLink, withRepoEntry } from './repoConfig'
import { squashMessage } from './squashMessage'
import { fetchAll, loadRemotes, pickRemote, pushDialog } from './syncActions'

// ───────── the current repository ─────────

/** The current repository's files with staged changes (a conflicted file's index entry isn't one). */
function stagedFiles() {
  return (app.status?.files ?? []).filter((f) => !f.conflict && !f.untracked && f.index !== ' ')
}

/** The other worktree a local branch is checked out in, if any. */
export function otherWorktree(b: { kind: string; worktree?: string | null }) {
  const r = repo()
  return b.kind === 'local' && b.worktree && r && !samePath(b.worktree, r) ? b.worktree : null
}

/** Whether a merge / rebase / cherry-pick / revert is stopped in the current repository: Merge, Rebase and Interactive Rebase wait for it. */
export const stopped = () => !!app.status?.state.kind

/** The current branch, or HEAD's commit when detached: a revision to compare with. */
const currentRev = () => app.status?.branch ?? app.status?.head ?? 'HEAD'
/** The current branch, or `HEAD` when detached: how a title or dialog names it ("Merge x into HEAD"). */
export const currentLabel = () => app.status?.branch ?? 'HEAD'

// ───────── branches ─────────

export async function checkout(b: { name: string; kind: BranchInfo['kind'] | 'commit'; worktree?: string | null; remote?: string | null }) {
  const kind = b.kind
  if (kind === 'stash') return // refs/stash isn't listed as a branch
  if (b.kind === 'remote') {
    const local = app.branches.find((x) => x.kind === 'local' && x.name === splitRemote(b).branch)
    if (local && otherWorktree(local)) return checkout(local)
  }
  const wt = otherWorktree(b)
  if (wt) {
    if (
      await confirm(
        t('actions.checkedOutElsewhereTitle'),
        t('actions.checkedOutElsewhere', { branch: b.name, path: wt }),
        t('actions.openWorktree'),
      )
    )
      await openWorktree(wt)
    return
  }
  await checkoutCarrying(b.name, kind, b.name, t('actions.checkedOut', { ref: b.name }))
}

/**
 * git checkout `name`; when git refuses because uncommitted changes would be overwritten, offers to
 * carry them to the new branch (stash, check out, pop: IntelliJ's smart checkout) or to leave them
 * in the stash. `label`: how the user knows the ref; `success`: the toast after a plain checkout.
 */
async function checkoutCarrying(name: string, kind: CheckoutKind, label: string, success?: string) {
  const tried = await opOutcome(t('actions.opCheckout', { ref: label }), (r) => api.checkout(r, name, kind), {
    success,
    expect: ['local-changes'],
  })
  if (tried?.ok !== false || tried.code !== 'local-changes') return
  const res = await dialog({
    title: t('actions.carryTitle', { ref: label }),
    message: t('actions.carryMessage', { ref: label }),
    detail: tried.err,
    ok: t('actions.carryChanges'),
    alt: { label: t('actions.stashAndCheckout') },
  })
  if (!res) return
  const out = await op(t('actions.opCheckout', { ref: label }), (r) => api.checkoutCarry(r, name, kind, !res.alt))
  if (!out) return
  if (out.conflicts) toast('error', t('actions.carryConflicts', { ref: label }))
  else if (out.partial) toast('error', t('actions.carryPartial', { ref: label, error: out.error ?? '' }))
  else if (out.error) toast('error', t('actions.carryNotRestored', { ref: label, error: out.error }))
  else if (out.stashed) toast('success', t('actions.carryStashed', { ref: label }))
  else toast('success', t('actions.carryDone', { ref: label }))
}

/** New branch dialog, from `start` (shown as `startLabel`); without one the dialog asks for it too. */
export async function newBranch(start = '', startLabel = '') {
  const r = await dialog({
    title: startLabel ? t('actions.newBranchFrom', { start: startLabel }) : t('actions.newBranch'),
    fields: [
      { key: 'name', label: t('actions.branchName'), type: 'text', placeholder: 'feature/…' },
      ...(start ? [] : [{ key: 'start', label: t('actions.wtStart'), type: 'ref' as const, refs: 'any' as const, value: 'HEAD' }]),
      { key: 'checkout', label: t('actions.checkoutBranch'), type: 'checkbox', value: true },
    ],
    ok: t('common.create'),
  })
  const name = r?.name?.trim()
  if (!name) return
  await op(t('actions.opNewBranch', { branch: name }), (x) => api.createBranch(x, name, start || r!.start, !!r!.checkout), {
    success: t('actions.created', { branch: name }),
  })
}

export async function checkoutRevision() {
  const res = await dialog({
    title: t('actions.checkoutRevisionTitle'),
    fields: [{ key: 'rev', label: t('actions.revisionLabel'), type: 'ref', refs: 'any' }],
    ok: t('actions.checkout'),
  })
  if (!res) return
  const rev = String(res.rev)
  if (!rev) return toast('error', t('refs.pickerEmpty'))
  // a branch is checked out as in its menu, not detached
  const ref = app.branches.find((b) => b.full === rev || b.name === rev)
  if (ref?.kind === 'tag') await detachAtTag(ref.name)
  else if (ref) await checkout(ref)
  else await checkoutCarrying(rev, 'commit', rev)
}

export async function deleteBranch(b: BranchInfo) {
  if (b.kind === 'remote') {
    const msg = t('actions.deleteRemoteBranchConfirm', { branch: b.name })
    if (await confirm(t('actions.deleteRemoteBranchTitle'), msg, t('common.delete'), true)) await deleteBranchNamed(b.name, 'remote')
    return
  }
  const up = deletableUpstream(b.name, app.branches)
  const res = await dialog({
    title: t('actions.deleteBranchTitle'),
    message: t('actions.deleteBranchConfirm', { branch: b.name }),
    fields: up ? [{ key: 'remote', label: t('actions.alsoDeleteRemoteBranch', { branch: up }), type: 'checkbox', value: false }] : [],
    ok: t('common.delete'),
    danger: true,
  })
  if (!res) return
  if ((await deleteBranchNamed(b.name, 'local')) && up && res.remote) await deleteBranchNamed(up, 'remote')
}

/** Delete a branch (`-d`); when it isn't fully merged, offer to force it. True when it was deleted. */
export async function deleteBranchNamed(name: string, kind: BranchScope) {
  const out = await opOutcome(t('actions.opDelete', { branch: name }), (r) => api.deleteBranch(r, name, kind, false), {
    expect: ['branch-not-merged'],
  })
  if (out?.ok) return true
  const notMerged = out?.code === 'branch-not-merged'
  if (!notMerged || !(await confirm(t('actions.notMergedTitle'), t('actions.notMerged', { branch: name }), t('actions.forceDelete'), true)))
    return false
  return (await op(t('actions.opForceDelete', { branch: name }), (r) => api.deleteBranch(r, name, kind, true))) !== undefined
}

export async function renameBranch(b: BranchInfo) {
  const n = await promptText(t('actions.renameBranchTitle'), t('actions.newName'), b.name, t('common.rename'))
  if (n && n !== b.name) await op(t('actions.opRename', { branch: b.name }), (r) => api.renameBranch(r, b.name, n))
}

/** Merge `rev` into the current branch: plain (fast-forward when possible), always a merge commit, or squashed. */
export async function mergeInto(rev: string) {
  const r0 = repo()
  if (!r0) return
  if (stopped()) return toast('error', t('actions.finishCurrentFirst'))
  const cur = currentLabel()
  // its commits not in the current branch, oldest first: the count, and a squash's message
  const incoming = await api.incomingSubjects(r0, 'HEAD', rev).catch(() => null)
  const res = await dialog({
    title: t('actions.merge'),
    message:
      (incoming
        ? t('actions.mergeIntoCount', { rev, current: cur, count: incoming.length })
        : t('actions.mergeConfirm', { rev, current: cur })) +
      '\n\n' +
      t('actions.mergeMethodsHelp'),
    fields: [
      {
        key: 'method',
        label: t('actions.method'),
        type: 'select',
        value: 'merge',
        options: [
          { value: 'merge', label: t('actions.mergeMethodMerge') },
          { value: 'no-ff', label: t('actions.mergeMethodNoFf') },
          { value: 'squash', label: t('actions.mergeMethodSquash') },
        ],
      },
    ],
    ok: t('actions.merge'),
  })
  if (!res) return
  const method = res.method as MergeMethod
  let message = ''
  if (method === 'squash') {
    // the backend refuses too; asked here before the message is written
    if (stagedFiles().length) return toast('error', t('be.branches.squashStaged'))
    const m = await dialog({
      title: t('actions.squashMergeTitle', { rev, current: cur }),
      fields: [{ key: 'message', label: t('actions.commitMessage'), type: 'textarea', value: squashMessage(rev, incoming ?? []) }],
      ok: t('actions.merge'),
    })
    message = String(m?.message ?? '').trim()
    if (!message) return
  }
  await op(t('actions.opMerge', { rev }), (r) => api.merge(r, rev, method, message), { success: t('actions.merged', { rev }) })
}

export async function rebaseOnto(rev: string) {
  const cur = currentLabel()
  if (!(await confirm(t('actions.rebase'), t('actions.rebaseConfirm', { rev, current: cur }), t('actions.rebase')))) return
  await op(t('actions.opRebaseOnto', { rev }), (r) => api.rebase(r, rev), { success: t('actions.rebasedOnto', { rev }) })
}

// ───────── tags ─────────

export async function newTag(rev: string, label: string) {
  const { list: remotes, def } = await loadRemotes()
  const fields: Field[] = [
    { key: 'name', label: t('actions.tagName'), type: 'text', placeholder: 'v1.0.0' },
    { key: 'message', label: t('actions.tagMessage'), type: 'text' },
  ]
  if (remotes.length === 1) fields.push({ key: 'push', label: t('actions.pushTagTo', { remote: def }), type: 'checkbox', value: false })
  else if (remotes.length > 1)
    fields.push({
      key: 'push',
      label: t('actions.pushAfterCreating'),
      type: 'select',
      value: '',
      options: [
        { value: '', label: t('actions.dontPush') },
        ...remotes.map((x) => ({ value: x, label: t('actions.pushTo', { remote: x }) })),
      ],
    })
  const r = await dialog({ title: t('actions.newTagOn', { target: label }), fields, ok: t('actions.createTag') })
  const name = r?.name?.trim()
  if (!name) return
  const ok = await op(t('actions.opTag', { tag: name }), (x) => api.createTag(x, name, rev, r!.message ?? ''))
  const remote = remotes.length === 1 ? (r!.push ? def : '') : String(r!.push ?? '')
  if (ok !== undefined && remote)
    await op(t('actions.opPushTag', { tag: name, remote }), (x, cancel) => api.pushTag(x, remote, name, cancel), {
      success: t('actions.pushedTo', { tag: name, remote }),
      cancellable: true,
    })
}

/** a tag: its name and the commit it points to */
export type TagRef = Pick<BranchInfo, 'name' | 'hash'>

const detachAtTag = (tag: string) => checkoutCarrying(`refs/tags/${tag}`, 'tag', tag, t('actions.detachedAt', { tag }))

export async function checkoutTag(tag: TagRef) {
  const msg = t('actions.checkoutTagConfirm', { tag: tag.name, hash: short(tag.hash) })
  if (!(await confirm(t('actions.checkoutTagTitle'), msg, t('actions.checkout')))) return
  await detachAtTag(tag.name)
}

export async function pushTag(tag: TagRef) {
  const remote = await pickRemote(
    t('actions.pushTagTitle', { tag: tag.name }),
    t('actions.pushTagMessage', { tag: tag.name, hash: short(tag.hash) }),
    t('actions.push'),
  )
  if (remote)
    await op(t('actions.opPushTag', { tag: tag.name, remote }), (r, cancel) => api.pushTag(r, remote, tag.name, cancel), {
      success: t('actions.pushedTo', { tag: tag.name, remote }),
      cancellable: true,
    })
}

export async function deleteTag(tag: TagRef) {
  const msg = t('actions.deleteTagConfirm', { tag: tag.name })
  if (!(await confirm(t('actions.deleteTagTitle'), msg, t('common.delete'), true))) return
  await op(t('actions.opDeleteTag', { tag: tag.name }), (r) => api.deleteTag(r, tag.name), {
    success: t('actions.deletedTag', { tag: tag.name }),
  })
}

export async function deleteRemoteTag(tag: TagRef) {
  const msg = t('actions.deleteRemoteTagConfirm', { tag: tag.name })
  const remote = await pickRemote(t('actions.deleteRemoteTagTitle', { tag: tag.name }), msg, t('actions.deleteOnRemote'), true)
  if (remote)
    await op(t('actions.opDeleteRemoteTag', { tag: tag.name, remote }), (r) => api.deleteRemoteTag(r, remote, tag.name), {
      success: t('actions.deletedOn', { tag: tag.name, remote }),
    })
}

// ───────── Log / annotate ─────────

/** Switch to the Log and select a commit; if it isn't loaded, the Log filters on `ref` (default: the commit itself). */
export function showInLog(hash: string, ref = hash) {
  app.logFilter = logFilter()
  app.logReveal = { hash, ref }
  app.view = 'log'
}

/** Switch to the Log filtered on a file's history (all branches). */
export function showHistory(path: string) {
  app.logFilter = logFilter(path)
  app.view = 'log'
}

/** Open the Annotate tab for a file: in the working tree (rev null) or at a revision. */
export function annotate(path: string, rev: string | null = null, line?: number) {
  app.annotateBack = []
  app.annotate = { path, rev, line }
  app.view = 'annotate'
}

/** Annotate the file as it was before `c` (its parent), keeping the current one for Back. */
export function annotatePrevious(c: BlameCommit, line?: number) {
  if (!c.previous) return toast('info', c.uncommitted ? t('actions.notCommittedYet') : t('actions.addedIn', { hash: short(c.hash) }))
  if (app.annotate) app.annotateBack.push({ ...app.annotate })
  app.annotate = { path: c.previousPath || c.path, rev: c.previous, line }
}

export function annotateBack() {
  const prev = app.annotateBack.pop()
  if (prev) app.annotate = prev
}

// ───────── compare ─────────

/** Compare the current branch (A) with a branch, tag or commit (B): what B has that the current branch doesn't. */
export function compareWithCurrent(rev: string, mode: CompareMode = 'merge-base') {
  const r = repo()
  if (r) openCompare(r, currentRev(), rev, mode)
}

/** Compare a revision (A) with the files in the working tree, uncommitted changes included. */
export function compareWithWorkingTree(rev: string) {
  const r = repo()
  if (r) openCompare(r, rev, null, 'direct')
}

/** Compare two commits selected in the Log, older one as A. */
export function compareTwoCommits(older: string, newer: string) {
  const r = repo()
  if (r) openCompare(r, older, newer, 'direct')
}

/** The branch work in `path` is compared with and merged into (see repo_details), or null. */
export const baseBranch = async (path: string) => (await api.repoDetails([path]))[0]?.base ?? null

/**
 * Compare… : the current branch against its base branch (as Review Changes uses: see repo_details),
 * else its upstream; either side can be changed in the tab.
 */
export async function compareBranches() {
  const r = repo()
  if (!r) return
  const base = await baseBranch(r).catch(() => null)
  if (repo() !== r) return
  const has = (n: string) => app.branches.some((b) => b.kind !== 'tag' && b.name === n)
  const upstream = app.status?.upstream
  const a = base && base !== app.status?.branch ? base : upstream && has(upstream) ? upstream : currentRev()
  openCompare(r, a, currentRev())
}

// ───────── issue links ─────────

/** Issue Links…: the pattern of a repository's tracker references and where they link to. */
export async function editIssueLinks(path: string) {
  const cur = trackerLink(path)
  const r = await dialog({
    title: t('actions.issueLinksTitle', { repo: repoName(path) }),
    message: t('actions.issueLinksHelp'),
    fields: [
      { key: 'pattern', label: t('actions.issueLinksPattern'), type: 'text', value: cur?.pattern ?? '', placeholder: '[A-Z]+-\\d+' },
      {
        key: 'url',
        label: t('actions.issueLinksUrl'),
        type: 'text',
        value: cur?.url ?? '',
        placeholder: 'https://acme.atlassian.net/browse/$0',
      },
    ],
    ok: t('common.save'),
  })
  if (!r) return
  const pattern = String(r.pattern ?? '').trim()
  const url = String(r.url ?? '').trim()
  if (pattern) {
    try {
      new RegExp(pattern)
    } catch (e) {
      return toast('error', t('actions.issueLinksBadPattern', { error: String(e) }))
    }
    if (!/^https?:\/\//i.test(url)) return toast('error', t('actions.issueLinksBadUrl'))
  }
  app.config.issueLinks = withRepoEntry(app.config.issueLinks, path, pattern ? { pattern, url } : null)
  saveConfig()
}

// ───────── base branch ─────────

/** Store the chosen base branches (null: automatic again), tell the backend at once, and reload the branches (their marks) and the Log's graph. */
async function setChosenBase(path: string, branch: string | null) {
  const bases = (app.config.baseBranches = withRepoEntry(app.config.baseBranches, path, branch))
  saveConfig()
  try {
    await api.setBaseBranches(bases)
  } catch (e) {
    toast('error', String(e))
  }
  await refreshAll()
}

/**
 * Use as Base Branch…: remote branch `b` becomes the base branch of the current repository for
 * Review Changes, Compare…, Finish Worktree, protection and the Log's graph, after a dialog that
 * lists these. Kept in Stashwick's config; git is not changed.
 */
export async function useAsBaseBranch(b: BranchInfo) {
  const r = repo()
  if (!r || b.kind !== 'remote') return
  const current = app.branches.find((x) => x.base)
  const local = b.remote ? b.name.slice(b.remote.length + 1) : b.name
  const repoLabel = repoName(repoConfigKey(r))
  const intro = current
    ? t('actions.useAsBaseIntro', { repo: repoLabel, branch: b.name, current: current.name })
    : t('actions.useAsBaseIntroNone', { repo: repoLabel, branch: b.name })
  // Finish Worktree merges into a local branch: without one of this name it keeps its target (see local_base)
  const noLocal = app.branches.some((x) => x.kind === 'local' && x.name === local) ? '' : `\n\n${t('actions.useAsBaseNoLocal', { local })}`
  // the automatic base, when it is a remote branch, is protected whatever the choice
  const note =
    current?.kind === 'remote'
      ? t('actions.useAsBaseNoteKept', { current: current.name, branch: b.name })
      : t('actions.useAsBaseNote', { branch: b.name })
  const ok = await confirm(
    t('actions.useAsBaseTitle', { branch: b.name }),
    `${intro}\n${t('actions.useAsBaseChanges', { local })}${noLocal}\n\n${note}`,
    t('actions.useAsBase'),
  )
  if (ok && repo() === r) await setChosenBase(r, b.name)
}

/** Reset Base Branch to Automatic: the current repository finds its base branch again (origin/HEAD, then main/master). */
export async function resetBaseBranch() {
  const r = repo()
  if (r) await setChosenBase(r, null)
}

// ───────── commits ─────────

export async function resetTo(hash: string) {
  const cur = currentLabel()
  const r = await dialog({
    title: t('actions.resetTitle', { branch: cur, hash: short(hash) }),
    fields: [
      {
        key: 'mode',
        label: t('actions.mode'),
        type: 'select',
        value: 'mixed',
        options: [
          { value: 'soft', label: t('actions.resetSoft') },
          { value: 'mixed', label: t('actions.resetMixed') },
          { value: 'keep', label: t('actions.resetKeep') },
          { value: 'hard', label: t('actions.resetHard') },
        ],
      },
    ],
    ok: t('actions.reset'),
    danger: true,
  })
  if (r) await op(t('actions.opReset', { mode: r.mode }), (x) => api.reset(x, hash, r.mode as ResetMode))
}

/**
 * Which of `hashes` are already on the current branch's upstream (rewriting them needs a force push).
 * null when there is no upstream or it can't be read.
 */
async function pushedOf(r: string, hashes: string[]) {
  const upstream = app.status?.upstream
  if (!upstream) return null
  const unpushed = await api.log(r, { branches: [`${upstream}..HEAD`], skip: 0, limit: 0 }).catch(() => null)
  if (!unpushed) return null
  const set = new Set(unpushed.map((c) => c.hash))
  return { upstream, pushed: hashes.filter((h) => !set.has(h)) }
}

/** Edit the message of a commit on the current branch (HEAD is amended, older ones rebased). */
export async function rewordCommit(c: Commit) {
  const r = repo()
  if (!r) return
  // F2 reaches it for any commit (the menus leave it out for these; the backend refuses them too)
  if (c.protected) return toast('error', t('actions.protectedCommit', { hash: short(c.hash) }))
  let message: string
  try {
    message = (await api.commitDetail(r, c.hash)).message
  } catch (e) {
    return toast('error', String(e))
  }
  const isHead = app.status?.head === c.hash
  const p = await pushedOf(r, [c.hash])
  const warning = p?.pushed.length ? t('actions.pushedWarningEdit', { upstream: p.upstream }) : ''
  const res = await dialog({
    title: t('actions.editMessageTitle', { hash: short(c.hash) }),
    message: [isHead ? '' : t('actions.commitsRewritten'), warning].filter(Boolean).join('\n') || undefined,
    fields: [{ key: 'message', label: t('actions.commitMessage'), type: 'textarea', value: message }],
    ok: t('common.save'),
  })
  if (!res) return
  const msg = String(res.message ?? '')
  if (!msg.trim()) return toast('error', t('actions.emptyMessage'))
  if (msg.trim() === message.trim()) return
  await op(t('actions.opEditMessage', { hash: short(c.hash) }), (x) => api.reword(x, c.hash, msg), { success: t('actions.messageUpdated') })
}

/**
 * Squash commits of the current branch into one. `commits` newest first (Log order);
 * they don't have to be adjacent (later ones are moved up to the oldest, like IntelliJ).
 */
export async function squashCommits(commits: Commit[]) {
  const r = repo()
  if (!r || commits.length < 2) return
  if (commits.some((c) => c.parents.length > 1)) return toast('error', t('actions.mergeCommitsNoSquash'))
  const oldestFirst = [...commits].reverse()
  let messages: string[]
  try {
    messages = await Promise.all(oldestFirst.map((c) => api.commitDetail(r, c.hash).then((d) => d.message)))
  } catch (e) {
    return toast('error', String(e))
  }
  const p = await pushedOf(
    r,
    commits.map((c) => c.hash),
  )
  const warning = p?.pushed.length ? '\n' + t('actions.pushedWarningSquash', { upstream: p.upstream }) : ''
  const res = await dialog({
    title: t('actions.squashTitle', { count: commits.length }),
    message: t('actions.squashExplain') + warning,
    detail: oldestFirst.map((c) => `${short(c.hash)}  ${c.subject}`).join('\n'),
    fields: [{ key: 'message', label: t('actions.commitMessage'), type: 'textarea', value: messages.join('\n\n') }],
    ok: t('actions.squash'),
  })
  if (!res) return
  const message = String(res.message ?? '')
  if (!message.trim()) return toast('error', t('actions.emptyMessage'))
  await op(
    t('actions.opSquash', { count: commits.length }),
    (x) =>
      api.squash(
        x,
        commits.map((c) => c.hash),
        message,
      ),
    {
      success: t('actions.squashed', { count: commits.length }),
    },
  )
}

/** Open the Interactive Rebase dialog for the commits from `c` (inclusive) to HEAD. */
export async function interactiveRebaseFrom(c: Commit) {
  const r = repo()
  if (!r) return
  if (stopped()) return toast('error', t('actions.finishCurrentFirst'))
  let commits
  try {
    commits = await api.rebasePlan(r, c.hash)
  } catch (e) {
    return toast('error', String(e))
  }
  const p = await pushedOf(
    r,
    commits.map((x) => x.hash),
  )
  app.rebase = { repo: r, from: c.hash, commits, upstream: p?.upstream ?? null, pushed: p?.pushed ?? [] }
}

/**
 * Run the interactive rebase planned in the dialog. Returns false when nothing happened
 * (the dialog stays open to fix the plan); true when it ran, stopped at an `edit` line or a conflict.
 */
export async function runInteractiveRebase(from: string, steps: RebaseStep[]) {
  const out = await opOutcome(t('actions.opInteractiveRebase', { count: steps.length }), (x) => api.interactiveRebase(x, from, steps))
  const paused = app.status?.state.kind === 'rebasing'
  if (out?.ok) {
    if (paused) toast('info', t('actions.rebaseStoppedEdit'), 9000)
    else toast('success', t('actions.rebaseFinished'))
  }
  return out?.ok !== false || paused
}

/** The Commit tab's state for commitChanges: its checkboxes and what its file lists hold. */
interface CommitRequest {
  amend: boolean
  signoff: boolean
  andPush: boolean
  conflicts: number
  staged: number
  unstaged: string[]
}

/**
 * Commit with `message` what is staged (`staged` files). With nothing staged it offers to stage the
 * `unstaged` paths first; an empty message during a merge concludes the merge. Then the push dialog
 * if `andPush`. True when it committed.
 */
export async function commitChanges(message: string, o: CommitRequest): Promise<boolean> {
  const st = app.status
  if (!st) return false
  if (o.conflicts) {
    toast('error', t('actions.resolveConflictsFirst'))
    return false
  }
  const merging = st.state.kind === 'merging'
  if (!o.staged && !o.amend) {
    if (!o.unstaged.length && !st.state.kind) {
      toast('info', t('actions.nothingToCommit'))
      return false
    }
    if (o.unstaged.length) {
      if (
        !(await confirm(
          t('actions.nothingStagedTitle'),
          t('actions.nothingStaged', { count: o.unstaged.length }),
          t('actions.stageAllCommit'),
        ))
      )
        return false
      if ((await op(t('actions.opStageAll'), (r) => api.stage(r, o.unstaged))) === undefined) return false
    }
  }
  if (!message.trim() && !o.amend && !merging) {
    toast('error', t('actions.enterMessage'))
    return false
  }
  const res = await op(o.amend ? t('actions.opAmend') : t('actions.opCommit'), (r) =>
    !message.trim() && merging ? api.sequencer(r, 'merge', 'continue') : api.commit(r, message, o.amend, o.signoff),
  )
  if (res === undefined) return false
  toast('success', o.amend ? t('actions.amended') : t('actions.committed'))
  if (o.andPush) await pushDialog(null, o.amend)
  return true
}

/** Undo the last commit (HEAD): soft reset, so its changes are staged again. */
export async function undoCommit(c: Commit) {
  const st = app.status
  // HEAD is on its upstream when nothing is ahead of it
  if (
    st?.upstream &&
    !st.ahead &&
    !(await confirm(
      t('actions.undoCommit'),
      t('actions.undoPushedConfirm', { hash: short(c.hash), upstream: st.upstream }),
      t('actions.undoCommit'),
      true,
    ))
  )
    return
  await op(t('actions.opUndoCommit', { hash: short(c.hash) }), (x) => api.undoCommit(x, c.hash), { success: t('actions.commitUndone') })
}

/** Fold the staged changes into commit `c` (HEAD is amended, an older commit rewritten with the ones after it). */
export async function fixupCommit(c: Commit) {
  const r = repo()
  if (!r) return
  const staged = stagedFiles()
  if (!staged.length) return toast('info', t('actions.stageFirst'))
  const isHead = app.status?.head === c.hash
  const p = await pushedOf(r, [c.hash])
  const ok = await confirm(
    t('actions.fixupTitle', { hash: short(c.hash) }),
    [
      t('actions.fixupConfirm', { count: staged.length, subject: c.subject }),
      isHead ? '' : t('actions.fixupRewritten'),
      p?.pushed.length ? t('actions.pushedWarningFixup', { upstream: p.upstream }) : '',
    ]
      .filter(Boolean)
      .join('\n'),
    t('actions.fixup'),
    false,
    staged.map((f) => f.path).join('\n'),
  )
  if (ok) await op(t('actions.fixupTitle', { hash: short(c.hash) }), (x) => api.fixupCommit(x, c.hash), { success: t('actions.fixedUp') })
}

/** Run `f` on the current repository; an error becomes a toast. */
async function withRepo(f: (r: string) => Promise<unknown>) {
  const r = repo()
  if (r) await f(r).catch((e) => toast('error', String(e)))
}

/**
 * Create Pull Request: open the hosting site's page for a new pull request from local branch
 * `branch` into the base branch. When the branch isn't pushed (or has commits that aren't), offer
 * to push it first.
 */
export async function createPullRequest(branch: string) {
  const r = repo()
  if (!r) return
  const link = await api.pullRequestLink(r, branch).catch((e) => void toast('error', String(e)))
  if (!link) return
  if (link.unpushed !== 0) {
    const res = await dialog({
      title: t('actions.createPullRequest'),
      message:
        link.unpushed === null
          ? t('actions.prNotOnRemote', { branch, remote: link.remote })
          : t('actions.prUnpushed', { branch, remote: link.remote, count: link.unpushed }),
      ok: t('actions.pushEllipsis'),
      alt: { label: t('actions.prOpenAnyway') },
    })
    if (!res) return
    // opened only once the push went through
    if (!res.alt && !(await pushDialog(branch))) return
  }
  await api.openUrl(link.url).catch((e) => toast('error', String(e)))
}

/** Open the commit's page on the remote (GitHub, GitLab, Bitbucket…) in the browser. */
export const openCommitOnRemote = (c: Commit) => withRepo((r) => api.openCommitOnRemote(r, c.hash))

/** `message`: the full message when the caller already has it; else it's loaded (the log row has only the subject) */
export const copyCommitMessage = (c: Commit, message?: string) =>
  withRepo(async (r) =>
    copyName(message ?? (await api.commitDetail(r, c.hash)).message, {
      copied: t('actions.copiedCommitMessage'),
      failed: t('actions.copyCommitMessageFailed'),
    }),
  )

/** the commit as a patch that `git am` can apply */
export const copyCommitPatch = (c: Commit) =>
  withRepo(async (r) =>
    copyName(await api.commitPatch(r, c.hash), { copied: t('actions.copiedCommitPatch'), failed: t('actions.copyCommitPatchFailed') }),
  )

/**
 * Cherry-pick or revert `c`. `ask`: with options (record origin, don't commit); a merge commit
 * always asks which parent its changes are taken relative to. `describe`: how a parent is shown
 * (its subject and branch when the caller knows them).
 */
export async function pickCommit(kind: 'pick' | 'revert', c: Commit, ask = false, describe: (hash: string) => string = short) {
  const merge = c.parents.length > 1
  let options: PickOptions = {}
  if (ask || merge) {
    const fields: Field[] = []
    if (kind === 'pick') fields.push({ key: 'recordOrigin', label: t('actions.pickRecordOrigin'), type: 'checkbox', value: false })
    fields.push({ key: 'noCommit', label: t('actions.pickNoCommit'), type: 'checkbox', value: false })
    if (merge)
      fields.push({
        key: 'mainline',
        label: t('actions.pickParent'),
        type: 'select',
        value: '1',
        options: c.parents.map((p, i) => ({
          value: String(i + 1),
          label: t('actions.pickParentOption', { n: i + 1, commit: describe(p) }),
        })),
      })
    const res = await dialog({
      title: kind === 'pick' ? t('actions.pickTitle', { hash: short(c.hash) }) : t('actions.revertTitle', { hash: short(c.hash) }),
      message: merge ? t('actions.pickMergeHelp') : undefined,
      fields,
      ok: kind === 'pick' ? t('log.cherryPick') : t('log.revertCommit'),
    })
    if (!res) return
    options = { recordOrigin: !!res.recordOrigin, noCommit: !!res.noCommit, mainline: merge ? Number(res.mainline) : null }
  }
  const title = kind === 'pick' ? t('actions.opCherryPick', { hash: short(c.hash) }) : t('actions.opRevert', { hash: short(c.hash) })
  await op(title, (r) => (kind === 'pick' ? api.cherryPick(r, c.hash, options) : api.revert(r, c.hash, options)), {
    success: options.noCommit ? t('actions.pickStaged') : undefined,
  })
}

// ───────── conflicts, in-progress operations, stash ─────────

/** Resolve a conflicted file with one side's version (or its deletion). True when it worked. */
export async function acceptSide(path: string, side: 'ours' | 'theirs') {
  return (
    (await op(side === 'ours' ? t('actions.opAcceptOurs', { path }) : t('actions.opAcceptTheirs', { path }), (r) =>
      api.acceptSide(r, path, side),
    )) !== undefined
  )
}

export async function sequencer(action: SequencerAction) {
  const kind = app.status?.state.kind
  const opName = kind && stateOp[kind]
  if (!opName) return
  if (
    action === 'abort' &&
    !(await confirm(t('actions.abortTitle', { op: opName }), t('actions.abortConfirm', { op: opName }), t('common.abort'), true))
  )
    return
  await op(`${opName} --${action}`, (r) => api.sequencer(r, opName, action))
}

export async function stashChanges() {
  const r = await dialog({
    title: t('actions.stashTitle'),
    fields: [
      { key: 'message', label: t('actions.message'), type: 'text' },
      { key: 'untracked', label: t('actions.includeUntracked'), type: 'checkbox', value: true },
    ],
    ok: t('actions.stash'),
  })
  if (r) await op(t('actions.stash'), (x) => api.stashPush(x, r.message ?? '', !!r.untracked), { success: t('actions.changesStashed') })
}

// ───────── ignore ─────────

const preview = (ps: string[]) => (ps.length <= 3 ? ps.join('  ') : `${ps.slice(0, 3).join('  ')}  … (${ps.length})`)

/**
 * Ignore unversioned files: pick this file / its folder / its extension, and .gitignore or
 * .git/info/exclude. `files` are repo-relative; with `dirs` (a folder row) only the folder is offered.
 */
export async function addToGitignore(files: string[], dirs: string[] = []) {
  if (!repo()) return
  const folders = dirs.length ? dirs : [...new Set(files.map((f) => splitPath(f).dir).filter(Boolean))]
  let choices: { value: string; label: string; patterns: string[] }[]
  try {
    const none = Promise.resolve([] as string[])
    const [f, d, e] = await Promise.all([
      dirs.length ? none : api.ignorePatterns(files, 'file'),
      api.ignorePatterns(folders, 'dir'),
      dirs.length ? none : api.ignorePatterns(files, 'ext'),
    ])
    choices = [
      { value: 'file', label: t('actions.ignoreFiles', { count: f.length, patterns: preview(f) }), patterns: f },
      { value: 'dir', label: t('actions.ignoreFolders', { count: d.length, patterns: preview(d) }), patterns: d },
      { value: 'ext', label: t('actions.ignoreExtensions', { count: e.length, patterns: preview(e) }), patterns: e },
    ].filter((c) => c.patterns.length)
  } catch (err) {
    return toast('error', String(err))
  }
  if (!choices.length) return
  const res = await dialog({
    title: t('actions.addToGitignore'),
    message: t('actions.ignoreRootNote'),
    fields: [
      {
        key: 'what',
        label: t('actions.ignore'),
        type: 'select',
        value: choices[0].value,
        options: choices.map(({ value, label }) => ({ value, label })),
      },
      {
        key: 'where',
        label: t('actions.writeTo'),
        type: 'select',
        value: 'shared',
        options: [
          { value: 'shared', label: t('actions.ignoreShared') },
          { value: 'local', label: t('actions.ignoreLocal') },
        ],
      },
    ],
    ok: t('common.add'),
  })
  const c = res && choices.find((x) => x.value === res.what)
  if (!c) return
  const local = res!.where === 'local'
  const out = await op(local ? t('actions.addToExclude') : t('actions.addToGitignore'), (x) => api.addToIgnore(x, c.patterns, local))
  if (out) toast('success', out)
}

// ───────── remotes ─────────

export async function addRemote() {
  const r = repo()
  if (!r) return
  const existing = await api.remoteNames(r).catch(() => [] as string[])
  const res = await dialog({
    title: t('actions.addRemoteTitle'),
    fields: [
      { key: 'name', label: t('actions.name'), type: 'text', value: existing.length ? '' : 'origin', placeholder: 'upstream' },
      { key: 'url', label: t('actions.url'), type: 'text', placeholder: 'https://github.com/org/project.git' },
      { key: 'fetch', label: t('actions.fetchAfterAdding'), type: 'checkbox', value: true },
    ],
    ok: t('common.add'),
  })
  if (!res) return
  const name = String(res.name ?? '').trim()
  const url = String(res.url ?? '').trim()
  if (!name || !url) return toast('error', t('actions.enterNameAndUrl'))
  const ok = await op(t('actions.opAddRemote', { remote: name }), (x) => api.remoteAdd(x, name, url), {
    success: res.fetch ? undefined : t('actions.addedRemote', { remote: name }),
  })
  if (ok !== undefined && res.fetch) await fetchAll()
}

export async function renameRemote(rm: Remote) {
  const n = await promptText(
    t('actions.renameRemoteTitle', { remote: rm.name }),
    t('actions.renameRemoteLabel'),
    rm.name,
    t('common.rename'),
  )
  if (n && n !== rm.name)
    await op(t('actions.opRenameRemote', { remote: rm.name }), (x) => api.remoteRename(x, rm.name, n), {
      success: t('actions.renamedRemote', { remote: rm.name, newName: n }),
    })
}

export async function removeRemote(rm: Remote) {
  const msg = t('actions.removeRemoteConfirm', { remote: rm.name })
  if (!(await confirm(t('actions.removeRemoteTitle'), msg, t('common.remove'), true))) return
  await op(t('actions.opRemoveRemote', { remote: rm.name }), (x) => api.remoteRemove(x, rm.name), {
    success: t('actions.removedRemote', { remote: rm.name }),
  })
}

/** Change the fetch and push URL of a remote; only the fields that were edited are written. */
export async function editRemoteUrls(rm: Remote) {
  const url0 = rm.urls[0] ?? ''
  const push0 = rm.pushUrls[0] ?? ''
  const extra = [
    rm.urls.length > 1 ? t('actions.multipleFetchUrls', { count: rm.urls.length }) : '',
    rm.pushUrls.length > 1 ? t('actions.multiplePushUrls', { count: rm.pushUrls.length }) : '',
  ]
    .filter(Boolean)
    .join('\n')
  const res = await dialog({
    title: t('actions.changeUrlTitle', { remote: rm.name }),
    message: extra || undefined,
    fields: [
      { key: 'url', label: t('actions.url'), type: 'text', value: url0 },
      { key: 'push', label: t('actions.pushUrl'), type: 'text', value: push0 },
    ],
    ok: t('common.save'),
  })
  if (!res) return
  const url = String(res.url ?? '').trim()
  const push = String(res.push ?? '').trim()
  if (!url) return toast('error', t('actions.urlEmpty'))
  if (url === url0 && push === push0) return
  await op(
    t('actions.changeUrlTitle', { remote: rm.name }),
    async (x) => {
      const out: string[] = []
      if (url !== url0) out.push(await api.remoteSetUrl(x, rm.name, url, false))
      if (push !== push0) out.push(await api.remoteSetUrl(x, rm.name, push, true))
      return out.filter(Boolean).join('\n')
    },
    { success: t('actions.updatedRemote', { remote: rm.name }) },
  )
}

// ───────── clone / init ─────────

/** Clone a repository into a folder, add it to the workspace and select it. */
export async function cloneRepository() {
  // default parent: the last one used, else the folder next to the active (or first) repo
  const near = repo() ?? workspace().repos[0]
  const res = await dialog({
    title: t('actions.cloneTitle'),
    message: t('actions.cloneExplain'),
    fields: [
      { key: 'url', label: t('actions.repoUrl'), type: 'text', placeholder: 'https://github.com/org/project.git' },
      { key: 'parent', label: t('actions.cloneInto'), type: 'folder', value: app.config.cloneParent || (near ? parentDir(near) : '') },
      { key: 'name', label: t('actions.cloneFolderName'), type: 'text', placeholder: 'project' },
    ],
    ok: t('actions.clone'),
  })
  if (!res) return
  const url = String(res.url ?? '').trim()
  const parent = String(res.parent ?? '').trim()
  if (!url) return toast('error', t('actions.enterCloneUrl'))
  if (!parent) return toast('error', t('actions.chooseCloneFolder'))
  let name = String(res.name ?? '').trim()
  if (!name) name = await api.cloneDirName(url)
  const path = joinPath(parent, name)
  app.config.cloneParent = parent
  saveConfig()
  const out = await op(t('actions.opClone', { name }), () => api.cloneRepo(parent, url, name), {
    global: true,
    success: t('actions.clonedInto', { path }),
  })
  if (out === undefined) return
  await addRepoPaths([path], true)
  await openWorktree(path)
}

/** Run `git init` in a folder (or just add it if it already is a repository) and select it. */
export async function initRepository() {
  const dir = await open({ directory: true, title: t('actions.chooseInitFolder') })
  if (!dir || Array.isArray(dir)) return
  const title = t('actions.opInit', { name: repoName(dir) })
  let out = await opOutcome(title, () => api.initRepo(dir, false), { global: true, expect: ['inside-repository'] })
  if (out?.ok === false && out.code === 'inside-repository') {
    if (!(await confirm(t('actions.insideRepoTitle'), t('actions.insideRepo', { error: out.err }), t('actions.createRepository')))) return
    out = await opOutcome(title, () => api.initRepo(dir, true), { global: true })
  }
  if (!out?.ok) return
  await addRepoPaths([dir])
  await openWorktree(dir)
}
