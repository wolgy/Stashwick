// Every dialog, menu, panel and view, opened with the largest data in repos.ts. `open` runs in the
// page, on the app's own modules (AppModules); a scene is ready when `wait` matches, and `check` is
// what gets checked (default: `wait`). A new dialog, menu or panel gets a line here.
import { big, conflicted, finishable, longBranch, longSubject, longTag, longWorktree, otherBranch, small } from './repos'

export interface AppModules {
  store: typeof import('../../src/lib/store.svelte')
  actions: typeof import('../../src/lib/actions')
  sync: typeof import('../../src/lib/syncActions')
  wt: typeof import('../../src/lib/worktreeActions')
  menus: typeof import('../../src/lib/menus')
  api: typeof import('../../src/lib/api').api
  t: typeof import('../../src/lib/i18n').t
  /** right-click (or, with `left`, click) the first element matching the selector */
  menu: (selector: string, left?: boolean) => void
  /** click the open menu's item with this translated text */
  item: (key: string) => Promise<void>
  /** a branch or tag of the open repository */
  ref: (name: string, kind?: 'local' | 'remote' | 'tag') => import('../../src/lib/api').BranchInfo
  /** show the commit a branch is on in the Log, and wait until it is selected and stays so */
  inLog: (branch: string) => Promise<void>
  /** resolves when the selector matches */
  until: (selector: string) => Promise<void>
}
export interface Scene {
  name: string
  repo?: string
  view?: 'commit' | 'log'
  open?: (m: AppModules, a: typeof args) => unknown
  wait: string
  check?: string
}
/** what `open` can use of this file: it runs in the page, without its imports */
export const args = { big, finishable, longBranch, longSubject, longTag, longWorktree, otherBranch }

const kind =
  (prefix: string, base: Pick<Scene, 'wait' | 'check'>) =>
  (name: string, open: Scene['open'], extra: Partial<Scene> = {}): Scene => ({ name: `${prefix}: ${name}`, open, ...base, ...extra })
const dialog = kind('dialog', { wait: '.dialog' })
const menu = kind('menu', { wait: '.menu' })
const panel = kind('panel', { wait: '.panel', check: '.panel' })

export const scenes: Scene[] = [
  // ───── views ─────
  { name: 'view: commit', wait: '.commitview .file', check: '.app' },
  { name: 'view: commit, by folder', open: (m) => (m.store.app.config.settings.groupByDir = true), wait: '.dir-row', check: '.app' },
  { name: 'view: commit, ordinary names', repo: small, wait: '.commitview .files', check: '.app' },
  { name: 'view: log, ordinary names', repo: small, view: 'log', wait: '.crow', check: '.app' },
  { name: 'view: log', view: 'log', wait: '.crow', check: '.app' },
  {
    name: 'view: log, a commit with 70 labels',
    view: 'log',
    open: (m) => m.inLog('main'),
    wait: '.details .detail-refs .rlabel',
    check: '.app',
  },
  {
    name: 'view: log, a file of a commit',
    view: 'log',
    open: async (m, a) => {
      await m.inLog(a.longBranch)
      await m.until('.details .cfile')
      m.menu('.details .cfile:not(.cdir)', true)
    },
    wait: '.modal',
    check: '.modal',
  },
  {
    name: 'view: log, filtered on a branch',
    view: 'log',
    open: (m, a) => (m.store.app.logFilter.branches = [`refs/heads/${a.longBranch}`]),
    wait: '.chip',
    check: '.app',
  },
  {
    name: 'view: annotate',
    open: (m, a) => m.api.status(a.big).then((s) => m.actions.annotate(s.files.find((f) => f.path.endsWith('.java'))!.path)),
    wait: '.tabs .ann.on',
    check: '.app',
  },
  {
    name: 'view: compare',
    open: (m, a) => m.actions.compareWithWorkingTree(a.otherBranch),
    wait: '.compare .cfile',
    check: '.app',
  },
  {
    name: 'view: compare, picking A',
    open: async (m) => {
      m.actions.compareWithWorkingTree('main')
      await m.until('.pbtn')
      m.menu('.pbtn', true)
    },
    wait: '.pop .item',
    check: '.pop',
  },
  {
    name: 'view: compare, picking B',
    open: async (m, a) => {
      m.actions.compareWithWorkingTree(a.longBranch)
      await m.until('.picker ~ .picker .pbtn')
      m.menu('.picker ~ .picker .pbtn', true)
    },
    wait: '.pop .item',
    check: '.pop',
  },
  {
    name: 'view: overview',
    open: (m) => {
      m.store.app.overview = true
      m.store.app.view = 'overview'
    },
    wait: '.overview tbody tr',
    check: '.app',
  },
  {
    name: 'view: every tab open',
    // a linked worktree: with the Finish button too
    open: async (m, a) => {
      await m.store.setActiveRepo(a.finishable)
      const s = await m.api.status(a.big)
      m.actions.annotate(s.files.find((f) => f.path.endsWith('.java'))!.path)
      m.store.app.overview = true
      m.actions.compareWithWorkingTree(a.otherBranch)
    },
    wait: '.tabs .ann ~ .ann ~ .ann',
    check: '.app',
  },
  {
    name: 'view: commit, a line selected',
    open: async (m) => {
      await m.until('.commitview .file')
      m.menu('.commitview .file', true)
      await m.until('.diffview .gut.mark')
      document.querySelector('.diffview .gut.mark')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
    },
    wait: '.select-row.on',
    check: '.app',
  },
  { name: 'view: stopped merge', repo: conflicted, wait: '.banner', check: '.app' },
  {
    name: 'view: merge tool',
    repo: conflicted,
    open: async (m) => {
      await m.until('.banner') // the repository's status has loaded
      m.store.app.mergeFile = m.store.app.status!.files.find((f) => f.conflict)!.path
    },
    wait: '.tool .foot, .tool .head',
    check: '.tool',
  },

  // ───── panels and popups ─────
  { name: 'popup: branches', open: (m) => (m.store.app.branchesOpen = true), wait: '.popup .item', check: '.popup' },
  panel('worktrees', (m) => (m.store.app.worktreesOpen = true), { wait: '.panel .srow' }),
  panel('remotes', (m) => (m.store.app.remotesOpen = true), { wait: '.panel .srow' }),
  panel('stashes', (m) => (m.store.app.stashOpen = true), { wait: '.panel .srow' }),
  panel(
    'a stash',
    async (m) => {
      m.store.app.stashOpen = true
      await m.until('.srow')
      m.menu('.srow:nth-child(2) button', true)
    },
    { wait: '.panel .cfile' },
  ),
  panel('settings', (m) => (m.store.app.settingsOpen = true)),
  panel('interactive rebase', async (m) => {
    const c = await m.api.log(m.store.repo()!, { branches: ['main..HEAD'], skip: 0, limit: 0 })
    await m.actions.interactiveRebaseFrom(c.at(-1)!)
  }),
  {
    name: 'panel: console',
    open: (m, a) => {
      m.store.app.console = Array.from({ length: 30 }, (_, id) => ({
        id,
        time: 0,
        title: `Push '${a.longBranch}'`,
        output: `${a.longSubject}\n${a.longBranch.repeat(4)}`,
        ok: id % 3 > 0,
        repo: a.longWorktree,
      }))
      m.store.app.consoleOpen = true
    },
    wait: '.console',
    check: '.console',
  },
  {
    name: 'toasts: errors at once',
    open: (m, a) => {
      for (let i = 0; i < 8; i++) m.store.toast('error', `Couldn't push ${a.longBranch}: ${a.longSubject}`)
    },
    wait: '.toast:nth-child(8)',
    check: '.toasts',
  },

  // ───── menus ─────
  menu('workspaces', (m) => m.menu('.sidebar .ws', true)),
  menu('repository', (m) => m.menu('.sidebar .repo')),
  menu(
    'repository, Move to Workspace',
    async (m) => {
      m.menu('.sidebar .repo')
      await m.item('sidebar.moveToWorkspace')
    },
    { wait: '.menu .sub' },
  ),
  menu('section', (m) => m.menu('.sidebar .section')),
  menu('worktree in the sidebar', (m) => m.menu('.sidebar .wtrow')),
  menu('branch', (m, a) => {
    m.store.showMenu(new MouseEvent('contextmenu', { clientX: 300, clientY: 200 }), m.menus.branchMenuItems(m.ref(a.otherBranch)))
  }),
  menu('remote branch', (m, a) => {
    m.store.showMenu(
      new MouseEvent('contextmenu', { clientX: 300, clientY: 200 }),
      m.menus.branchMenuItems(m.ref(`origin/${a.longBranch}`, 'remote')),
    )
  }),
  menu(
    'commit',
    async (m) => {
      await m.until('.crow')
      m.menu('.crow')
    },
    { view: 'log' },
  ),
  menu(
    'commit, its branches',
    async (m) => {
      await m.inLog('main')
      m.menu('.crow.sel')
      await m.item('log.branchesMenu')
    },
    { view: 'log', wait: '.menu .sub' },
  ),
  menu(
    'commit, its tags',
    async (m) => {
      await m.inLog('main')
      m.menu('.crow.sel')
      await m.item('log.tagsMenu')
    },
    { view: 'log', wait: '.menu .sub' },
  ),
  menu(
    'commit, one of its branches',
    async (m) => {
      await m.inLog('main')
      m.menu('.crow.sel')
      await m.item('log.branchesMenu')
      await m.until('.sub .has-sub')
      m.menu('.sub .has-sub > button', true)
    },
    { view: 'log', wait: '.sub .sub' },
  ),
  menu(
    'label for several branches',
    async (m) => {
      await m.inLog('main')
      m.menu('.crow.sel .rlabel')
    },
    { view: 'log' },
  ),
  menu(
    'file, Copy Path',
    async (m) => {
      await m.until('.file')
      m.menu('.file')
      await m.until('.menu .has-sub')
      m.menu('.menu .has-sub > button', true)
    },
    { wait: '.menu .sub' },
  ),

  // ───── dialogs ─────
  dialog('scan folder', (m) => {
    m.menu('.sidebar .actions button:last-child', true)
    m.item('sidebar.scanFolder')
  }),
  dialog('move to section', (m) => {
    m.menu('.sidebar .repo')
    m.item('sidebar.moveToSection')
  }),
  dialog('delete workspace', (m) => {
    m.menu('.sidebar .ws', true)
    m.item('sidebar.deleteWorkspace')
  }),
  dialog('issue links', (m, a) => m.actions.editIssueLinks(a.longWorktree)),
  dialog('new branch from', (m, a) => m.actions.newBranch(a.longBranch, a.longBranch)),
  dialog('new branch', (m) => m.actions.newBranch()),
  dialog('checkout revision', (m) => m.actions.checkoutRevision(), { wait: '.pop .item', check: '.pop' }),
  dialog('rename branch', (m, a) => m.actions.renameBranch(m.ref(a.longBranch))),
  dialog('delete branch', (m, a) => m.actions.deleteBranch(m.ref(a.longBranch))),
  dialog('delete remote branch', (m, a) => m.actions.deleteBranch(m.ref(`origin/${a.longBranch}`, 'remote'))),
  dialog('merge', (m, a) => m.actions.mergeInto(a.otherBranch)),
  dialog('rebase', (m, a) => m.actions.rebaseOnto(a.otherBranch)),
  dialog('new tag', (m, a) => m.actions.newTag(a.longBranch, a.longBranch)),
  dialog('delete tag', (m, a) => m.actions.deleteTag(m.ref(a.longTag, 'tag'))),
  dialog('delete tag on remote', (m, a) => m.actions.deleteRemoteTag(m.ref(a.longTag, 'tag'))),
  dialog('use as base branch', (m, a) => m.actions.useAsBaseBranch(m.ref(`origin/${a.longBranch}`, 'remote'))),
  dialog('new worktree', (m, a) => m.wt.newWorktree({ name: a.longBranch, kind: 'local' })),
  dialog('new worktree from a remote branch', (m, a) =>
    m.wt.newWorktree({ name: `origin/${a.otherBranch}-2`, kind: 'remote', remote: 'origin' }),
  ),
  dialog(
    'new worktree, picking a branch',
    async (m, a) => {
      m.wt.newWorktree({ name: a.longBranch, kind: 'local' })
      await m.until('.dialog .pbtn')
      m.menu('.dialog .pbtn', true)
    },
    { wait: '.pop .item', check: '.pop' },
  ),
  dialog('finish worktree', (m, a) => m.wt.finishWorktree(a.finishable)),
  dialog("finish worktree, can't", (m, a) => m.wt.finishWorktree(a.big)),
  dialog('remove worktree', async (m, a) =>
    m.wt.removeWorktree((await m.api.worktreeList(a.big)).find((w) => w.branch === a.otherBranch)!),
  ),
  dialog('move worktree', async (m, a) => m.wt.moveWorktree((await m.api.worktreeList(a.big)).find((w) => w.branch === a.otherBranch)!)),
  dialog('pull', (m) => m.sync.pullDialog()),
  dialog('push', (m) => m.sync.pushDialog()),
  dialog('push rejected', (m, a) =>
    m.store.dialog({
      title: m.t('actions.pushRejectedTitle', { branch: a.longBranch }),
      message: m.t('actions.pushServerRefused'),
      detail: Array(60).fill(`remote: ${a.longSubject}`).join('\n'),
      ok: m.t('actions.opPullRebase'),
      alt: { label: m.t('actions.forcePush'), danger: true },
    }),
  ),
  dialog('reset', (m) => m.actions.resetTo(m.store.app.status!.head!)),
  dialog('edit message', async (m) =>
    m.actions.rewordCommit((await m.api.log(m.store.repo()!, { branches: ['HEAD'], skip: 0, limit: 1 }))[0]),
  ),
  dialog('squash 60 commits', async (m) =>
    m.actions.squashCommits((await m.api.log(m.store.repo()!, { branches: ['main..HEAD'], skip: 0, limit: 0 })).slice(0, 60)),
  ),
  dialog('cherry-pick a merge of 16', async (m) =>
    m.actions.pickCommit('pick', (await m.api.log(m.store.repo()!, { branches: ['main'], skip: 0, limit: 1 }))[0], true),
  ),
  dialog('stash', (m) => m.actions.stashChanges()),
  dialog('ignore files', async (m, a) =>
    m.actions.addToGitignore((await m.api.status(a.big)).files.filter((f) => f.untracked).map((f) => f.path)),
  ),
  dialog('add remote', (m) => m.actions.addRemote()),
  dialog('edit remote', async (m, a) => m.actions.editRemoteUrls((await m.api.remoteList(a.big))[3])),
  dialog('remove remote', async (m, a) => m.actions.removeRemote((await m.api.remoteList(a.big))[3])),
  dialog('clone', (m) => m.actions.cloneRepository()),
]
