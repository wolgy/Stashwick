// Context menus shared by several views: branches, tags, worktrees, and the Copy and Open items of files.
import { api, type BranchInfo } from './api'
import { app, repo, copyName, openWorktree, openInEditor, openInTerminal, listedRepo, type MenuItem } from './store.svelte'
import { t } from './i18n'
import { samePath, joinPath, repoName, splitPath } from './paths'
import { sourceRoot, jvmReference } from './sourceRoots'
import { chosenBase } from './repoConfig'
import {
  checkout,
  checkoutTag,
  compareWithCurrent,
  createPullRequest,
  deleteBranch,
  deleteRemoteTag,
  deleteTag,
  mergeInto,
  newBranch,
  otherWorktree,
  pushTag,
  rebaseOnto,
  renameBranch,
  resetBaseBranch,
  showInLog,
  stopped,
  useAsBaseBranch,
  type TagRef,
} from './actions'
import { pullBranch, pushDialog } from './syncActions'
import { finishWorktree, newWorktree, removeWorktreeOf, reviewWorktree, updateFromBase } from './worktreeActions'

/** Context-menu items for a local or remote branch, shared by the Log branch tree and Branches popup (tags: tagMenuItems). */
export function branchMenuItems(b: BranchInfo, extra: (MenuItem | '-')[] = []): (MenuItem | '-')[] {
  const cur = app.status?.branch
  const isCur = b.kind === 'local' && b.current
  const items: (MenuItem | '-')[] = []
  if (!isCur) items.push({ label: t('actions.checkout'), action: () => checkout(b) })
  items.push({ label: t('actions.newBranchFromRef', { ref: b.name }), action: () => newBranch(b.name, b.name) })
  if (!isCur && cur) {
    items.push(
      '-',
      { label: t('actions.mergeRefInto', { ref: b.name, current: cur }), disabled: stopped(), action: () => mergeInto(b.name) },
      { label: t('actions.rebaseOntoRef', { ref: b.name, current: cur }), disabled: stopped(), action: () => rebaseOnto(b.name) },
    )
  }
  const wt = otherWorktree(b)
  if (wt) items.unshift({ label: t('actions.openWorktreeNamed', { worktree: repoName(wt) }), action: () => openWorktree(wt) }, '-')
  if (!isCur && !wt) items.push({ label: t('actions.checkoutInNewWorktree'), action: () => newWorktree(b) })
  if (b.kind === 'remote' && cur) {
    items.push('-', { label: t('actions.pullRefInto', { ref: b.name, current: cur }), action: () => pullBranch(b) })
  }
  if (b.kind === 'remote') {
    const chosen = chosenBase(repo())
    items.push('-')
    if (chosen !== b.name) items.push({ label: t('actions.useAsBaseBranch'), action: () => useAsBaseBranch(b) })
    // on the chosen branch only; on all of them once it is gone (deleted on the remote), or there would be no way back
    if (chosen && (chosen === b.name || !app.branches.some((x) => x.kind === 'remote' && x.name === chosen)))
      items.push({ label: t('actions.resetBaseBranch'), action: () => resetBaseBranch() })
  }
  if (b.kind === 'local') {
    items.push('-')
    if (b.upstream && !b.gone)
      items.push({ label: isCur || otherWorktree(b) ? t('actions.pull') : t('actions.pullFfOnly'), action: () => pullBranch(b) })
    items.push(
      { label: t('actions.pushEllipsis'), action: () => pushDialog(b.name) },
      { label: t('actions.createPullRequestEllipsis'), action: () => createPullRequest(b.name) },
      { label: t('actions.renameEllipsis'), action: () => renameBranch(b) },
    )
  }
  items.push('-')
  if (!isCur) items.push({ label: t('actions.compareWithCurrent'), action: () => compareWithCurrent(b.name) })
  items.push({ label: t('actions.copyName'), action: () => copyName(b.name) }, ...extra)
  if (!isCur && !wt && !b.protected) items.push('-', { label: t('common.delete'), danger: true, action: () => deleteBranch(b) })
  // checked out in a linked worktree (this one or another): git can't delete it without removing that first
  else if (b.kind === 'local' && b.worktree && !samePath(b.worktree, listedRepo(repo()) ?? ''))
    items.push('-', { label: t('actions.deleteBranchAndWorktree'), danger: true, action: () => removeWorktreeOf(b) })
  return items
}

/** Context-menu items for a tag (Branches popup, Log branch tree). */
export function tagMenuItems(tag: TagRef, extra: (MenuItem | '-')[] = []): (MenuItem | '-')[] {
  const cur = app.status?.branch
  const items: (MenuItem | '-')[] = [
    { label: t('actions.checkoutEllipsis'), action: () => checkoutTag(tag) },
    { label: t('actions.newBranchFromRef', { ref: tag.name }), action: () => newBranch(tag.name, tag.name) },
  ]
  if (cur)
    items.push({
      label: t('actions.mergeRefInto', { ref: tag.name, current: cur }),
      disabled: stopped(),
      action: () => mergeInto(tag.name),
    })
  items.push(
    '-',
    { label: t('actions.showInLog'), action: () => showInLog(tag.hash, `refs/tags/${tag.name}`) },
    { label: t('actions.compareWithCurrent'), action: () => compareWithCurrent(tag.name) },
    { label: t('actions.copyName'), action: () => copyName(tag.name) },
    { label: t('actions.pushTagEllipsis'), action: () => pushTag(tag) },
    ...extra,
    '-',
    { label: t('actions.deleteEllipsis'), danger: true, action: () => deleteTag(tag) },
    { label: t('actions.deleteOnRemoteEllipsis'), danger: true, action: () => deleteRemoteTag(tag) },
  )
  return items
}

/** What worktreeMenuItems puts around its own items, and which of them it disables. */
interface WorktreeMenuOptions {
  /** the first item: how to open the checkout */
  open: MenuItem
  /** the checked-out branch, for Copy Branch Name */
  branch?: string | null
  /** the folder is gone: Open in Editor and Open in Terminal are disabled */
  noFolder?: boolean
  noReview?: boolean
  noFinish?: boolean
  /** the main worktree: Finish Branch… instead of Finish Worktree… */
  main?: boolean
  /** runs before Finish */
  beforeFinish?: () => void
  /** items before Review Changes */
  extra?: (MenuItem | '-')[]
  /** items at the end */
  tail?: (MenuItem | '-')[]
}

/**
 * Context-menu items for a worktree or checkout at `path` (Worktrees panel, sidebar, Overview):
 * `open`, Open in Editor, Open in Terminal, Copy Name / Branch Name / Path, then `extra`, Review
 * Changes, Update from Base…, Finish Worktree… (Finish Branch… for the main worktree) and `tail`.
 */
export function worktreeMenuItems(path: string, o: WorktreeMenuOptions): (MenuItem | '-')[] {
  return [
    o.open,
    { label: t('actions.openInEditor'), disabled: o.noFolder, action: () => openInEditor([path]) },
    { label: t('actions.openInTerminal'), disabled: o.noFolder, action: () => openInTerminal(path) },
    ...copyItems(path, o.branch),
    '-',
    ...(o.extra ?? []),
    { label: t('actions.reviewChanges'), disabled: o.noReview, action: () => reviewWorktree(path) },
    { label: t('actions.updateFromBaseEllipsis'), disabled: o.noReview || !o.branch, action: () => updateFromBase(path) },
    {
      label: t(o.main ? 'actions.finishBranchEllipsis' : 'actions.finishWorktreeEllipsis'),
      disabled: o.noFinish,
      action: () => {
        o.beforeFinish?.()
        finishWorktree(path)
      },
    },
    ...(o.tail ?? []),
  ]
}

/** Copy Name / Copy Branch Name / Copy Path for a checkout; Copy Branch Name is disabled without a branch (detached, unknown). */
export function copyItems(path: string, branch?: string | null): MenuItem[] {
  return [
    { label: t('actions.copyName'), action: () => copyName(repoName(path)) },
    { label: t('actions.copyBranchName'), disabled: !branch, action: () => copyName(branch!) },
    { label: t('actions.copyPath'), action: () => copyName(path) },
  ]
}

/** Open in Editor for a file of a past commit or a compared revision: it opens the working-tree
 * file, greyed out when the working tree has no such file. */
export function openInEditorItem(path: string, root = repo() ?? ''): MenuItem {
  const there = root ? api.pathExists(root, path).catch(() => false) : Promise.resolve(false)
  return { label: t('actions.openInEditor'), disabled: there.then((exists) => !exists), action: () => openInEditor([path], root) }
}

/**
 * Copy Path/Reference (as in IntelliJ IDEA): a submenu that copies, for files given by their paths
 * from the repository `root`:
 * - the absolute path, the file name;
 * - the path from the content root (the module folder, see `api.contentRoots`), from the source
 *   root (`src/main/java`…, see `sourceRoot`) and from the repository root;
 * - the Copy Reference (`com.acme.Foo`) of a JVM source file.
 * Several files are copied one per line (each once). Each item shows what it copies (the first
 * file's); an item that doesn't apply to every file is left out (e.g. the path from the content root
 * of a folder that is a module itself). Folders (a nested repository, an untracked folder) may be
 * listed with a trailing `/`, which is dropped. The content roots are looked up when the submenu is
 * first opened.
 */
export function copyPathMenu(selected: string[], root = repo() ?? ''): MenuItem {
  const paths = [...new Set(selected.map((p) => p.replace(/\/+$/, '')))]
  const hint = (values: string[]) => elide(values[0] + (values.length > 1 ? ` (+${values.length - 1})` : ''))
  /** an item, or nothing when a file has no such value (or an empty one) */
  const item = (label: string, values: (string | null)[]): MenuItem[] =>
    values.every((v): v is string => !!v) ? [{ label, hint: hint(values), action: () => copyValues(values) }] : []
  const copyValues = (values: string[]) => {
    const name = hint(values)
    copyName(values.join('\n'), { copied: t('store.copied', { name }), failed: t('store.copyFailed', { name }) })
  }
  const after = (dir: string, p: string) => (dir ? p.slice(dir.length + 1) : p)

  const load = async (): Promise<(MenuItem | '-')[]> => {
    const none = paths.map(() => '')
    const dirs = root ? await api.contentRoots(root, paths).catch(() => none) : none
    const fromContent = paths.map((p, i) => after(dirs[i], p))
    const fromSource = fromContent.map((p) => {
      const s = sourceRoot(p)
      return s === null ? null : after(s, p)
    })
    return [
      ...item(
        t('actions.copyAbsolutePath'),
        paths.map((p) => (root ? joinPath(root, p) : null)),
      ),
      ...item(
        t('actions.copyFileName'),
        paths.map((p) => splitPath(p).name),
      ),
      '-',
      ...item(t('actions.copyPathFromContentRoot'), fromContent),
      ...item(t('actions.copyPathFromSourceRoot'), fromSource),
      ...item(t('actions.copyPathFromRoot'), paths),
      '-',
      ...item(t('actions.copyReference'), fromContent.map(jvmReference)),
    ]
  }
  let items: Promise<(MenuItem | '-')[]> | undefined
  // a failed load is tried again when the submenu next opens
  const retry = (e: unknown): never => {
    items = undefined
    throw e
  }
  return { label: t('actions.copyPathReference'), disabled: !paths.length, submenu: () => (items ??= load().catch(retry)) }
}

/** A long path cut at the front, keeping the end (the file name), for a menu hint. */
const elide = (s: string, max = 48) => (s.length > max ? '…' + s.slice(s.length - max + 1) : s)
