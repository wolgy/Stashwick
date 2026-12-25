<script lang="ts">
  import Icon from './Icon.svelte'
  import {
    api,
    noteDiff,
    type BranchInfo,
    type Commit,
    type CommitDetail,
    type FileDiff,
    type ChangedFile,
    type LogQuery,
  } from '../lib/api'
  import { app, overlayOpen, repo, showMenu, setCopySource, saveConfig, toast, type MenuItem } from '../lib/store.svelte'
  import { layoutGraph, newGraphState, laneColor, mainColor, MAIN, LOCAL_MAIN, type GraphRow, type GraphState } from '../lib/graph'
  import {
    annotate,
    compareWithCurrent,
    compareWithWorkingTree,
    compareTwoCommits,
    checkout,
    checkoutTag,
    newBranch,
    newTag,
    resetTo,
    rebaseOnto,
    squashCommits,
    rewordCommit,
    interactiveRebaseFrom,
    pickCommit,
    undoCommit,
    fixupCommit,
    openCommitOnRemote,
    copyCommitMessage,
    copyCommitPatch,
  } from '../lib/actions'
  import { branchMenuItems, tagMenuItems, copyPathMenu, openInEditorItem } from '../lib/menus'
  import { newWorktree } from '../lib/worktreeActions'
  import { commitMenuRefs, nestIfMore } from '../lib/commitMenu'
  import { splitter, sizeStore, copyText, splitRemote, fmtDate, short, isModKey } from '../lib/ui'
  import { fileLabel } from '../lib/paths'
  import { jumpKeepsSet, soleRef } from '../lib/branchSet'
  import { clickSelection, clickKind } from '../lib/selection'
  import { commitFileSides } from '../lib/blameSides'
  import { COLS, COL_DEFAULT, fitColumn, dragWidth, fitLayout, graphWidth, laneX, LANE, type Col } from '../lib/logColumns'
  import { untrack } from 'svelte'
  import { t } from '../lib/i18n'
  import { rowLabels, labelText, labelRefs, labelsTip, stackOf } from '../lib/refLabels'
  import type { RefKind } from '../lib/bindings/RefKind'
  import { newest } from '../lib/newest'
  import DiffView from './DiffView.svelte'
  import RefIcons from './RefIcons.svelte'
  import CommitDetails from './CommitDetails.svelte'
  import LogBranchTree from './LogBranchTree.svelte'

  // false while another tab is shown: the Log stays mounted (hidden) so coming back doesn't load it again
  let { active }: { active: boolean } = $props()

  const ROW = 24
  /** rows drawn above and below the view, so a quick scroll doesn't show blank rows before they render */
  const OVERSCAN_ROWS = 10
  /** the next page loads this many rows before the end of the loaded ones, so scrolling down doesn't stop at it */
  const PREFETCH_ROWS = 30
  /** a commit's dot tooltip, by its main color (see mainColor) */
  const mainTip = (c: Commit) => {
    const m = mainColor(c)
    return t(m === LOCAL_MAIN ? 'log.inLocalMainOnly' : m === MAIN ? 'log.inMain' : 'log.notInMain')
  }

  // raw: these lists get large and are only ever replaced, never mutated in place
  let commits = $state.raw<Commit[]>([])
  let graph = $state.raw<GraphRow[]>([])
  let graphState: GraphState = newGraphState()
  let exhausted = $state(false)
  let loading = $state(false)
  let error = $state<string | null>(null)
  let selected = $state<string | null>(null)
  // multi-selection (⌘/Ctrl-click, Shift-click); `selected` is the one shown in the details panel
  let marked = $state<string[]>([])
  let anchor: string | null = null
  const markedSet = $derived(new Set(marked))
  // raw: only ever replaced, and a commit can list tens of thousands of files
  let detail = $state.raw<CommitDetail | null>(null)
  /** a newer selection wins over slower details still loading */
  const detailLoad = newest()
  let detailTimer: ReturnType<typeof setTimeout> | undefined
  // the log row can only show the labels that fit; the details list them all (from the loaded rows, so
  // they follow ref moves; a commit outside the loaded rows shows none)
  const detailRefs = $derived.by(() => {
    const h = detail?.hash
    return h ? (commits.find((c) => c.hash === h)?.refs ?? []) : []
  })

  let scroller = $state<HTMLDivElement>()
  let scrollTop = $state(0)
  let viewH = $state(600)

  let diffFile = $state<ChangedFile | null>(null)
  let commitDetails = $state<CommitDetails>()
  let fileDiff = $state.raw<FileDiff | null>(null) // only replaced; large diffs would be proxied line by line
  /** a newer file (or commit, or repository) wins over a slower diff still loading */
  const fileLoad = newest()
  let textFilter = $state<HTMLInputElement>()

  /** Escape closes the diff. ⌘F / Ctrl+F goes to the text filter instead of the webview's find,
   * which only sees the rows drawn on screen (the list is virtual) and not the whole history. */
  function onWindowKey(e: KeyboardEvent) {
    if (!active) return
    if (diffFile) {
      if (e.key === 'Escape') diffFile = null
      return
    }
    if (overlayOpen() || !isModKey(e, 'f')) return
    e.preventDefault()
    textFilter?.focus()
    textFilter?.select()
  }

  // ───── column widths (see logColumns.ts) ─────
  // 0 = auto: fit the content of the loaded commits. Dragging a header edge pins a width; double-click returns to auto.
  const colStores = { author: sizeStore('log.col.author', 0), date: sizeStore('log.col.date', 0), hash: sizeStore('log.col.hash', 0) }
  let colW = $state<Record<Col, number>>({ author: colStores.author.get(), date: colStores.date.get(), hash: colStores.hash.get() })
  let centerW = $state(0)
  /** the room for the list and the commit's details */
  let mainW = $state(0)
  let mainH = $state(0)
  /** narrow: the details go under the list, so that both stay readable */
  const below = $derived(mainW > 0 && mainW < 780)
  /** in a list narrower than this the hashes are left out: the subjects need the room (the details show the hash) */
  const HASH_MIN_LIST = 520
  /** with the details under it, the list keeps its filters and some commits */
  const LIST_MIN_H = 240
  const shownCols = $derived(centerW && centerW < HASH_MIN_LIST ? COLS.filter((c) => c !== 'hash') : COLS)
  /** the rows' width: without the scrollbar */
  let rowsW = $state(0)

  // text measuring via canvas (no DOM layout); results cached per string so reloads only measure new values
  let fonts = $state({ ui: '', mono: '' })
  const ctxs: Record<string, CanvasRenderingContext2D | null> = {}
  const textW = new Map<string, number>()
  function measure(s: string, kind: 'ui' | 'mono' = 'ui') {
    const key = kind + '\0' + s
    let w = textW.get(key)
    if (w === undefined) {
      let ctx = ctxs[kind]
      if (!ctx) {
        ctx = ctxs[kind] = document.createElement('canvas').getContext('2d')
        if (!ctx) return s.length * 7
        ctx.font = fonts[kind]
      }
      w = Math.ceil(ctx.measureText(s).width)
      textW.set(key, w)
    }
    return w
  }
  $effect(() => {
    if (!scroller) return
    const cs = getComputedStyle(scroller)
    const f = { ui: cs.font, mono: `12px ${cs.getPropertyValue('--mono')}` }
    if (f.ui !== fonts.ui || f.mono !== fonts.mono) {
      ctxs.ui = ctxs.mono = null
      textW.clear()
      fonts = f
    }
  })

  /** dates share a handful of formats: this many samples are enough and avoid formatting thousands of timestamps */
  const DATE_SAMPLES = 400
  const autoW = $derived.by((): Record<Col, number> => {
    if (!fonts.ui) return COL_DEFAULT // wait for the real font
    let author = 0
    let date = 0
    const seen = new Set<string>()
    for (const c of commits) {
      if (seen.has(c.author)) continue
      seen.add(c.author)
      author = Math.max(author, measure(c.author))
    }
    const step = Math.max(1, Math.floor(commits.length / DATE_SAMPLES))
    for (let i = 0; i < commits.length; i += step) date = Math.max(date, measure(fmtDate(commits[i].time)))
    const hash = commits.length ? measure(short(commits[0].hash), 'mono') : 0
    return { author: fitColumn('author', author), date: fitColumn('date', date), hash: fitColumn('hash', hash) }
  })
  const colWidth = (col: Col) => colW[col] || autoW[col]

  const filtered = $derived(!!(app.logFilter.author.trim() || app.logFilter.text.trim() || app.logFilter.path.trim()))
  const layout = $derived(
    fitLayout(rowsW || centerW, graphWidth(graph, filtered), {
      author: colWidth('author'),
      date: colWidth('date'),
      hash: shownCols.includes('hash') ? colWidth('hash') : 0,
    }),
  )
  const colStyle = $derived(COLS.map((col) => `--w-${col}:${layout.cols[col]}px`).join(';'))

  let c0 = 0
  function colDrag(col: Col) {
    return {
      onStart: () => (c0 = layout.cols[col]),
      onDelta: (dx: number) => {
        colW[col] = dragWidth(c0, dx)
        colStores[col].set(colW[col])
      },
    }
  }
  function colAuto(col: Col) {
    colW[col] = 0
    colStores[col].set(0)
  }

  // ───── loading ─────
  // A background reload (refs moved: commit, fetch…) loads as many pages as reach the selection and the
  // bottom of the view, so both stay put, if those are within the first KEEP_PAGES pages; further down it
  // loads one page and goes back to the top (reading thousands of commits again on every fetch is slow).
  const KEEP_PAGES = 2
  const pageLoad = newest()
  let keepLoaded = false
  /** the list for the current filters is loaded: what waits for it (Show in Log, a jump) can go on */
  let settled = $state(false)
  /** the Log's query for the current filters, from row `skip` on, at most `limit` rows (0: all) */
  function query(skip = 0, limit = 0): LogQuery {
    return {
      branches: [...app.logFilter.branches],
      author: app.logFilter.author || null,
      text: app.logFilter.text || null,
      path: app.logFilter.path || null,
      skip,
      limit,
      inMain: true,
      order: app.config.settings.logOrder,
      firstParent: app.config.settings.logFirstParent,
    }
  }
  /**
   * Where the main line starts, which the graph keeps in its first lane: the base branch's tip, or
   * its local branch's when that is only ahead of it (commits not pushed yet). None when the Log
   * doesn't list the base branch, or a text, user or path filter leaves gaps in its line.
   */
  function mainLineTip(q: LogQuery): string | null {
    const base = app.branches.find((b) => b.base)
    if (!base || q.author || q.text || q.path) return null
    // the base's own local branch (BranchInfo.baseLocal), not any branch tracking it
    const local = app.branches.find((b) => b.baseLocal && b.upstream === base.name && b.ahead > 0 && b.behind === 0)
    // with a branch filter, only what it lists
    const listed = (b: BranchInfo) => !q.branches?.length || q.branches.includes(b.name) || q.branches.includes(b.full)
    return [local, base].find((b) => b && listed(b))?.hash ?? null
  }
  /** the main line's tip the graph was laid out with (undefined: nothing laid out yet) */
  let laidTip: string | null | undefined
  // the branches (which one is the base) load beside the Log: when they say the main line starts
  // elsewhere than the graph has it, lay it out again
  $effect(() => {
    const tip = mainLineTip(query())
    if (laidTip === undefined || tip === laidTip) return
    due ??= 'refs'
    clearTimeout(debounce)
    if (untrack(() => active)) debounce = setTimeout(reload, 200)
  })
  /** `upTo` (with reset false): load the next pages up to that row (a jump to a branch head) */
  async function load(reset: boolean, upTo?: number) {
    const r = repo()
    if (!r) return
    const isNewest = pageLoad.begin()
    const pageSize = app.config.settings.logPageSize
    let limit = pageSize
    if (!reset && upTo !== undefined) limit = Math.max(1, Math.ceil((upTo + 1 - commits.length) / pageSize)) * pageSize
    let toTop = false
    if (reset && keepLoaded) {
      const sel = commits.findIndex((c) => c.hash === selected) + 1
      const need = Math.max(sel, Math.ceil((scrollTop + (scroller?.clientHeight || viewH)) / ROW))
      if (need > KEEP_PAGES * pageSize) toTop = true
      else limit = Math.max(1, Math.ceil(need / pageSize)) * pageSize
    }
    keepLoaded = false
    loading = true
    error = null
    try {
      const q = query(reset ? 0 : commits.length, limit)
      const page = await api.log(r, q)
      if (!isNewest()) return
      if (reset) {
        laidTip = mainLineTip(q)
        graphState = newGraphState(laidTip)
      }
      // first parents only: the other parents of a merge aren't listed, so no lines go to them
      const rows = layoutGraph(q.firstParent ? page.map((c) => ({ ...c, parents: c.parents.slice(0, 1) })) : page, graphState)
      commits = reset ? page : [...commits, ...page]
      graph = reset ? rows : [...graph, ...rows]
      exhausted = page.length < limit
      if (toTop && scroller) {
        scroller.scrollTop = 0
        scrollTop = 0
      }
      if (reset) {
        const have = new Set(commits.map((c) => c.hash))
        if (selected && !have.has(selected)) selected = null
        if (marked.some((h) => !have.has(h))) marked = marked.filter((h) => have.has(h))
      }
      if (reset && !selected && commits.length) select(commits[0].hash)
    } catch (e) {
      if (isNewest()) {
        error = String(e)
        commits = []
        graph = []
      }
    } finally {
      if (isNewest()) {
        loading = false
        if (reset) settled = true
      }
    }
  }

  // Show in Log: select the commit once the list for the current filters is loaded;
  // if it isn't among the loaded commits, filter on its ref (it is then the first row)
  $effect(() => {
    const want = app.logReveal
    if (!want || !active || !settled || loading) return
    jump = null // Show in Log came after a jump still under way
    const i = commits.findIndex((c) => c.hash === want.hash)
    if (i >= 0) {
      app.logReveal = null
      reveal(want.hash, i)
    } else if (onlyShown !== want.ref && !error) app.logFilter.branches = [want.ref]
    else app.logReveal = null
  })
  /** select the commit of row `i` and scroll it to the middle of the view */
  function reveal(hash: string, i: number) {
    select(hash)
    if (scroller) scroller.scrollTop = Math.max(0, i * ROW - scroller.clientHeight / 2)
  }

  // Jump to a branch's head (a click in the branch tree). Unlike Show in Log it never filters: when the
  // head isn't among the loaded pages, the backend finds its row and the Log loads the pages up to it.
  // A branch filter that hides the head gives way to all branches; the author / text / path filters
  // stay, and when they hide it a message says so and the view stays where it is.
  let jump = $state.raw<{ hash: string; name: string } | null>(null)
  const jumpLookup = newest()
  /** the list for the current filters is loaded and shown: a jump can take its next step */
  const idle = () => active && settled && !loading
  $effect(() => {
    const want = jump
    if (want && idle()) untrack(() => jumpStep(want))
  })
  /** one step of a jump; the effect above runs the next one once the pages or filters it asked for are loaded */
  async function jumpStep(want: { hash: string; name: string }) {
    const done = (i: number) => {
      jump = null
      if (i >= 0) reveal(want.hash, i)
    }
    const i = commits.findIndex((c) => c.hash === want.hash)
    const r = repo()
    if (i >= 0 || !r || error) return done(i)
    const isNewest = jumpLookup.begin()
    // a reload or another page that started meanwhile (filters, refs, scrolling) made the answer stale:
    // the effect runs the step again after it
    const still = () => isNewest() && jump === want && idle()
    const q = query()
    try {
      const row = await api.logRow(r, q, want.hash)
      if (!still()) return
      if (row !== null && row >= commits.length && !exhausted) return void load(false, row)
      if (row === null && q.branches?.length) {
        const all = await api.logRow(r, { ...q, branches: [] }, want.hash)
        if (!still()) return
        if (all !== null) return void (app.logFilter.branches = [])
      }
      done(-1)
      if (row === null) toast('info', t('log.jumpHidden', { branch: want.name }))
    } catch (e) {
      if (!still()) return
      done(-1)
      toast('error', String(e))
    }
  }
  /** a jump asked for after Show in Log replaces it, as Show in Log replaces a jump */
  function jumpTo(b: BranchInfo) {
    app.logReveal = null
    // a branch outside the set of branches shown: all branches. Not settled until they are loaded,
    // so the jump doesn't look for the head in the rows of the set.
    if (!jumpKeepsSet(app.logFilter.branches, b.full, b.current)) {
      app.logFilter.branches = []
      settled = false
    }
    jump = { hash: b.hash, name: b.name }
  }

  // Another repository or other filters: start from the top; only the refs moved (commit, fetch…):
  // reload in place (see load). Hidden, the Log only notes that a reload is due and runs it when shown.
  let due: 'filters' | 'refs' | null = null
  let seenKey = ''
  let seenRefs = -1
  let seenRepo: string | null = null
  let debounce: ReturnType<typeof setTimeout>
  function reload() {
    clearTimeout(debounce)
    if (!due) return
    keepLoaded = due === 'refs'
    due = null
    load(true)
  }
  $effect(() => {
    const refs = app.refsToken
    const r = app.config.activeRepo
    const f = app.logFilter
    const key = JSON.stringify([r, f.branches, f.path, f.author, f.text, app.config.settings.logOrder, app.config.settings.logFirstParent])
    if (key !== seenKey) due = 'filters'
    else if (refs !== seenRefs) due ??= 'refs'
    else return // the same filters again (Show in Log, Show History)
    seenKey = key
    seenRefs = refs
    if (r !== seenRepo) {
      seenRepo = r
      untrack(clear)
    }
    settled = false
    clearTimeout(debounce)
    if (untrack(() => active)) debounce = setTimeout(reload, 200)
  })
  // shown again: put back the scroll position (hiding may reset it) and run the reload that came due meanwhile
  $effect(() => {
    if (!active) return
    untrack(() => {
      if (scroller && scroller.scrollTop !== scrollTop) scroller.scrollTop = scrollTop
      reload()
    })
  })

  /** Another repository: drop the previous one's commits right away instead of showing them until the load. */
  function clear() {
    laidTip = undefined
    pageLoad.cancel()
    detailLoad.cancel()
    fileLoad.cancel()
    jumpLookup.cancel()
    jump = null
    commits = []
    graph = []
    exhausted = false
    error = null
    loading = true
    selected = null
    marked = []
    anchor = null
    detail = null
    diffFile = null
    scrollTop = 0
    if (scroller) scroller.scrollTop = 0
  }

  /** `wait` (ms): load the details only if no other commit is selected meanwhile (key repeat) */
  async function select(hash: string, keepMarked = false, wait = 0) {
    selected = hash
    if (!keepMarked) {
      marked = [hash]
      anchor = hash
    }
    const r = repo()
    if (!r) return
    clearTimeout(detailTimer)
    if (wait) {
      // the wait is part of the request: a newer selection meanwhile drops it
      const isNewest = detailLoad.begin()
      await new Promise((res) => (detailTimer = setTimeout(res, wait)))
      if (!isNewest()) return
    }
    await detailLoad.run(
      api.commitDetail(r, hash),
      (d) => (detail = d),
      () => (detail = null),
    )
  }

  /** A click on a row selects as clickSelection does, with two rules of the Log's own: the last marked
   * row stays marked, and the details (`selected`) follow the row clicked, or the last marked one when
   * the click unmarked the one shown. */
  function clickRow(c: Commit, e: MouseEvent) {
    const how = clickKind(e)
    if (how === 'plain') return select(c.hash)
    let next = clickSelection(
      { keys: marked, anchor },
      c.hash,
      commits.map((x) => x.hash),
      how,
    )
    if (!next.keys.length) next = { keys: [c.hash], anchor: c.hash }
    marked = next.keys
    anchor = next.anchor
    if (marked.includes(c.hash)) select(c.hash, true)
    else if (selected === c.hash) select(marked[marked.length - 1], true)
  }

  async function openFile(f: ChangedFile) {
    const r = repo()
    if (!r || !detail) return
    diffFile = f
    fileDiff = null
    await fileLoad.run(
      api.commitFileDiff(r, detail.hash, detail.parents, f.path, f.origPath),
      (d) => (fileDiff = d),
      (e) => (fileDiff = noteDiff(String(e))),
    )
  }
  function stepFile(d: number) {
    if (detail && diffFile) commitDetails?.step(d)
  }

  // ───── virtual list ─────
  const start = $derived(Math.max(0, Math.floor(scrollTop / ROW) - OVERSCAN_ROWS))
  const end = $derived(Math.min(commits.length, Math.ceil((scrollTop + viewH) / ROW) + OVERSCAN_ROWS))
  function onScroll() {
    if (!active) return
    scrollTop = scroller!.scrollTop
    if (!exhausted && !loading && scrollTop + viewH > (commits.length - PREFETCH_ROWS) * ROW) load(false)
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'F2') {
      const c = commits.find((c) => c.hash === selected)
      if (c) {
        e.preventDefault()
        rewordCommit(c)
      }
      return
    }
    if (!['ArrowDown', 'ArrowUp', 'PageDown', 'PageUp', 'Home', 'End'].includes(e.key)) return
    e.preventDefault()
    const i = commits.findIndex((c) => c.hash === selected)
    const page = Math.floor(viewH / ROW)
    const delta = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page, Home: -1e9, End: 1e9 }[e.key]!
    const n = Math.max(0, Math.min(commits.length - 1, i + delta))
    if (commits[n]) {
      // holding ↓ moves the selection at once and loads the details where it stops
      select(commits[n].hash, false, 120)
      const top = n * ROW
      if (top < scroller!.scrollTop) scroller!.scrollTop = top
      else if (top + ROW > scroller!.scrollTop + viewH) scroller!.scrollTop = top + ROW - viewH
    }
  }

  // ───── graph drawing ─────
  /** lanes past the graph column's width aren't drawn: a repository with hundreds of stale branches
   * has hundreds of lanes passing every row, and the column shows at most GRAPH_MAX_W (logColumns.ts) px of them */
  const lanesShown = $derived(Math.ceil(layout.graph / LANE))
  const shownEdges = <T,>(edges: T[], lane: (e: T) => number) => edges.filter((e) => lane(e) < lanesShown)
  function curve(x1: number, y1: number, x2: number, y2: number) {
    if (x1 === x2) return `M${x1} ${y1}L${x2} ${y2}`
    const my = (y1 + y2) / 2
    return `M${x1} ${y1}C${x1} ${my} ${x2} ${my} ${x2} ${y2}`
  }

  // ───── menus ─────
  function commitMenu(c: Commit, e: MouseEvent) {
    if (marked.length > 1 && markedSet.has(c.hash)) return multiMenu(e)
    select(c.hash)
    const merge = c.parents.length > 1
    const busy = !!app.status?.state.kind // a merge / rebase / cherry-pick in progress
    // on a protected branch (a remote's main, master or default branch): its history can't be changed
    const rewrite: (MenuItem | '-')[] = c.protected
      ? []
      : [
          {
            label: t('log.undoCommit'),
            disabled: busy || app.status?.head !== c.hash || c.parents.length !== 1,
            action: () => undoCommit(c),
          },
          '-',
          { label: t('log.editCommitMessage'), shortcut: 'F2', action: () => rewordCommit(c) },
          { label: t('log.fixupCommit'), disabled: merge || busy, action: () => fixupCommit(c) },
          { label: t('log.rebaseFromHere'), disabled: merge || busy, action: () => interactiveRebaseFrom(c) },
        ]
    /** a parent of the merge commit in the pick / revert dialog: hash, subject and first branch when loaded */
    const describeCommit = (h: string) => {
      const p = commits.find((x) => x.hash === h)
      const ref = p?.refs.find((r) => r.kind !== 'tag')
      return p ? `${short(h)} ${p.subject}${ref ? ` (${ref.name})` : ''}` : short(h)
    }
    // IntelliJ IDEA's order (see GitHub issue #5)
    const items: (MenuItem | '-')[] = [
      { label: t('log.copyRevisionNumber'), action: () => copyText(c.hash) },
      {
        label: t('log.copy'),
        submenu: async () => [
          { label: t('log.copySubject'), action: () => copyText(c.subject) },
          { label: t('log.copyMessage'), action: () => copyCommitMessage(c) },
          { label: t('log.copyPatch'), disabled: merge, action: () => copyCommitPatch(c) },
        ],
      },
      { label: t('log.cherryPick'), action: () => pickCommit('pick', c, false, describeCommit) },
      { label: t('log.cherryPickOptions'), action: () => pickCommit('pick', c, true, describeCommit) },
      '-',
      { label: t('log.checkoutRevision'), action: () => checkout({ name: c.hash, kind: 'commit' }) },
      { label: t('log.compareWithCurrent'), action: () => compareWithCurrent(c.hash, 'direct') },
      { label: t('log.compareWithWorkingTree'), action: () => compareWithWorkingTree(c.hash) },
      '-',
      { label: t('log.resetHere'), danger: true, action: () => resetTo(c.hash) },
      { label: t('log.revertCommit'), action: () => pickCommit('revert', c, false, describeCommit) },
      { label: t('log.revertCommitOptions'), action: () => pickCommit('revert', c, true, describeCommit) },
      ...rewrite,
      '-',
      ...refItems(c),
      { label: t('log.newBranch'), action: () => newBranch(c.hash, short(c.hash)) },
      { label: t('log.newWorktreeHere'), action: () => newWorktree({ name: c.hash, kind: 'commit' }) },
      { label: t('log.newTag'), action: () => newTag(c.hash, short(c.hash)) },
      '-',
      { label: t('log.openOnRemote'), action: () => openCommitOnRemote(c) },
    ]
    showMenu(e, items)
  }

  /** a listed branch or tag, or a tag by its name and commit (all its menu needs) */
  type MenuRef = BranchInfo | { name: string; kind: 'tag'; hash: string }
  const refMenu = (b: MenuRef) => (b.kind === 'tag' ? tagMenuItems(b) : branchMenuItems(b))
  /** "Branch 'x' ▸" / "Tag 'v1' ▸": a branch's or tag's menu as a submenu (commit menu, labels standing for several names) */
  const refSubmenu = (b: MenuRef): MenuItem => ({
    label: b.kind === 'tag' ? t('log.tagMenu', { tag: b.name }) : t('log.branchMenu', { branch: b.name }),
    submenu: async () => refMenu(b),
  })

  /**
   * The commit menu's "Branch 'x' ▸" and "Tag 'v1' ▸" submenus, each opening the branch tree's menu for
   * that ref (so a branch has Merge, Rebase and Push… there); more than 2 branches go into one
   * "Branches ▸", more than 1 tag into one "Tags ▸". A commit without such a branch gets
   * "Rebase onto This Commit" instead, as in IntelliJ IDEA.
   */
  function refItems(c: Commit): MenuItem[] {
    const { branches, tags } = commitMenuRefs(c.refs)
    // the labels can lag behind the branch list for a moment (a reload pending): skip what it lacks
    const infos = branches.flatMap((r) => app.branches.filter((b) => b.kind === r.kind && b.name === r.name))
    const branchItems = infos.map(refSubmenu)
    // the tag menu needs only the name and the commit, which the row has (the branch list gives a tag its commit's hash too)
    const tagItems = tags.map((r) => refSubmenu({ name: r.name, kind: 'tag', hash: c.hash }))
    return [
      ...(branches.length
        ? nestIfMore(branchItems, 2, (all) => ({ label: t('log.branchesMenu'), submenu: async () => all }))
        : // rebasing onto HEAD does nothing
          [{ label: t('log.rebaseOntoCommit'), disabled: app.status?.head === c.hash, action: () => rebaseOnto(c.hash) }]),
      ...nestIfMore(tagItems, 1, (all) => ({ label: t('log.tagsMenu'), submenu: async () => all })),
    ]
  }

  function multiMenu(e: MouseEvent) {
    const list = commits.filter((c) => markedSet.has(c.hash)) // newest first
    const merges = list.some((c) => c.parents.length > 1)
    // no Squash when one of them is on a protected branch (its history can't be changed)
    const squash: (MenuItem | '-')[] = list.some((c) => c.protected)
      ? []
      : [
          '-',
          {
            label: t(merges ? 'log.squashCommitsNoMerges' : 'log.squashCommits', { count: list.length }),
            disabled: merges,
            action: () => squashCommits(list),
          },
        ]
    showMenu(e, [
      { label: t('log.copyRevisionNumbers'), action: () => copyText(list.map((c) => c.hash).join('\n')) },
      ...(list.length === 2
        ? ['-' as const, { label: t('log.compareTwo'), action: () => compareTwoCommits(list[1].hash, list[0].hash) }]
        : []),
      ...squash,
    ])
  }

  // ───── a row's labels (see refLabels.ts, and the Log settings) ─────
  /** local branch → the remote of its upstream of the same name (`main` → `origin` for `origin/main`) */
  const upstreams = $derived.by(() => {
    const remotes = new Map(app.branches.filter((b) => b.kind === 'remote').map((b) => [b.name, b]))
    const m = new Map<string, string>()
    for (const b of app.branches) {
      const up = b.kind === 'local' && b.upstream ? remotes.get(b.upstream) : undefined
      const s = up && splitRemote(up)
      if (s && s.branch === b.name) m.set(b.name, s.remote)
    }
    return m
  })
  /** remote branch → its remote, for remotes with a `/` in their name */
  const remoteOf = $derived(new Map(app.branches.flatMap((b) => (b.kind === 'remote' ? [[b.name, splitRemote(b).remote] as const] : []))))
  const labelOpts = $derived({
    upstream: upstreams,
    remoteOf,
    tags: app.config.settings.logTagLabels,
    compact: app.config.settings.logCompactLabels,
  })
  // labels act like the branch tree: double-click checks out, right-click opens the branch's (tag's) menu
  type Ref = { name: string; kind: RefKind }
  /** the listed branch or tag behind a label (none for a detached HEAD) */
  const refInfo = (r: Ref) => app.branches.find((b) => b.kind === r.kind && b.name === r.name)
  /** check out the name a label shows (`origin & main`: the local `main`), as the branch tree does: a remote
   * branch checks out its local branch or creates a tracking one. A tag (on the commit `hash`) asks first, as
   * its menu's Checkout… and the Branches popup do. Not the current branch. */
  function labelCheckout(l: Ref & { current: boolean }, hash: string) {
    if (l.current || l.kind === 'head') return
    if (l.kind === 'tag') checkoutTag({ name: l.name, hash })
    else checkout(refInfo(l) ?? { name: l.name, kind: l.kind })
  }
  /** the menu of the branch or tag a label stands for; a label standing for several (an upstream folded in,
   * compact labels) lists them as "Branch 'x' ▸" / "Tag 'v1' ▸" submenus. `c`: the label's row, selected as a
   * right-click on the row does (a multi-selection holding it stays). */
  function labelMenu(refs: Ref[], e: MouseEvent, c?: Commit) {
    const list = refs.map(refInfo).filter((b): b is BranchInfo => !!b)
    if (!list.length) return c && commitMenu(c, e) // a detached HEAD has no menu of its own
    if (c && !markedSet.has(c.hash)) select(c.hash)
    showMenu(e, list.length === 1 ? refMenu(list[0]) : list.map(refSubmenu))
  }

  // ───── the branch filter (set in the branch tree, LogBranchTree) ─────
  let branchTree = $state<LogBranchTree>()
  /** the set of branches the Log shows (see branchSet.ts) */
  function setBranches(refs: string[]) {
    jump = null
    branchTree?.forgetPick()
    app.logFilter.branches = refs
  }
  /** the one revision the Log shows, when it is one (Show in Log's ref) */
  const onlyShown = $derived(soleRef(app.logFilter.branches))
  /** the branch filter as names, for its chip: the branches' short names, else as given (HEAD, a commit) */
  const shownNames = $derived(app.logFilter.branches.map((r) => app.branches.find((b) => b.full === r)?.name ?? r))
  /** ⌘C after clicking a commit copies its message (the one in the details panel when several are marked) */
  function commitCopy() {
    const c = commits.find((c) => c.hash === selected)
    return c && (() => copyCommitMessage(c, detail?.hash === c.hash ? detail.message : undefined))
  }

  function fileMenu(f: ChangedFile, e: MouseEvent) {
    if (!detail) return
    const hash = detail.hash
    showMenu(e, [
      { label: t('log.showDiff'), action: () => openFile(f) },
      { label: t('log.annotateAt', { hash: short(hash) }), disabled: f.status === 'D', action: () => annotate(f.path, hash) },
      { label: t('log.showHistory'), action: () => (app.logFilter.path = f.path) },
      openInEditorItem(f.path),
      '-',
      copyPathMenu([f.path]),
    ])
  }
</script>

<div class="logview">
  <LogBranchTree bind:this={branchTree} onSetBranches={setBranches} onJump={jumpTo} />

  <div class="main" class:below bind:clientWidth={mainW} bind:clientHeight={mainH}>
    <!-- commit table -->
    <div class="center" class:labels-first={app.config.settings.logLabelsFirst} style={colStyle} bind:clientWidth={centerW}>
      <div class="filters row">
        <input
          type="text"
          class="f-text"
          placeholder={t('log.filterText')}
          bind:this={textFilter}
          bind:value={app.logFilter.text}
          spellcheck="false"
        />
        <input type="text" class="f-user" placeholder={t('log.filterUser')} bind:value={app.logFilter.author} spellcheck="false" />
        <input type="text" class="f-path" placeholder={t('log.filterPath')} bind:value={app.logFilter.path} spellcheck="false" />
        {#if shownNames.length}
          <span class="chip" title={shownNames.join('\n')}>
            <span class="ellipsis">⎇ {shownNames.join(', ')}</span>
            <button class="flat x" onclick={() => setBranches([])} title={t('log.clearBranchFilter')}><Icon name="close" /></button>
          </span>
        {/if}
        {#if filtered}<button class="flat" onclick={() => Object.assign(app.logFilter, { text: '', author: '', path: '' })}>
            {t('log.clear')}
          </button>{/if}
        <select
          bind:value={app.config.settings.logOrder}
          onchange={saveConfig}
          title={t(app.config.settings.logOrder === 'topo' ? 'log.orderTopoTip' : 'log.orderDateTip')}
          aria-label={t('log.order')}
        >
          <option value="date">{t('log.orderDate')}</option>
          <option value="topo">{t('log.orderTopo')}</option>
        </select>
        <label class="row first-parent" title={t('log.firstParentTip')}>
          <input type="checkbox" bind:checked={app.config.settings.logFirstParent} onchange={saveConfig} />{t('log.firstParent')}
        </label>
      </div>
      <div class="thead row">
        <span class="th-graph" style="width:{layout.graph}px"></span>
        <span class="subject ellipsis">{t('log.subject')}</span>
        <span class="refs"></span>
        {#each shownCols as col}
          <span class="c-{col} th">
            {t(`log.${col}`)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span
              class="col-grip"
              title={t(colW[col] ? 'log.colGrip' : 'log.colGripAuto')}
              use:splitter={colDrag(col)}
              ondblclick={() => colAuto(col)}
            ></span>
          </span>
        {/each}
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class="scroller"
        bind:this={scroller}
        bind:clientHeight={viewH}
        bind:clientWidth={rowsW}
        onscroll={onScroll}
        tabindex="0"
        onkeydown={onKey}
        onpointerdown={(e) => setCopySource(commitCopy, e)}
        role="grid"
      >
        {#if error}
          <div class="empty">{error}</div>
        {:else if !commits.length && !loading}
          <div class="empty">{t('log.noCommits')}</div>
        {/if}
        <div style="height:{commits.length * ROW}px;position:relative">
          {#each commits.slice(start, end) as c, i (c.hash)}
            {@const idx = start + i}
            {@const g = graph[idx]}
            {@const ls = rowLabels(c.refs, labelOpts)}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <div
              class="crow row"
              class:sel={markedSet.has(c.hash)}
              class:merge={c.parents.length > 1}
              style="top:{idx * ROW}px"
              onclick={(e) => clickRow(c, e)}
              oncontextmenu={(e) => commitMenu(c, e)}
            >
              <svg class="graph" width={layout.graph} height={ROW}>
                {#if g && !filtered}
                  {#each shownEdges(g.passes, (p) => Math.min(p.from, p.to)) as p}<path
                      d={curve(laneX(p.from), 0, laneX(p.to), ROW)}
                      stroke={laneColor(p.color)}
                    />{/each}
                  {#each shownEdges(g.incoming, (p) => Math.min(p.from, g.col)) as p}<path
                      d={curve(laneX(p.from), 0, laneX(g.col), ROW / 2)}
                      stroke={laneColor(p.color)}
                    />{/each}
                  {#each shownEdges(g.outgoing, (p) => Math.min(p.to, g.col)) as p}<path
                      d={curve(laneX(g.col), ROW / 2, laneX(p.to), ROW)}
                      stroke={laneColor(p.color)}
                    />{/each}
                  <circle
                    cx={laneX(g.col)}
                    cy={ROW / 2}
                    r={c.parents.length > 1 ? 3 : 4}
                    fill={laneColor(g.color)}
                    stroke="var(--bg2)"
                    stroke-width="1.5"
                  >
                    <title>{mainTip(c)}</title>
                  </circle>
                {:else}
                  {@const m = mainColor(c)}
                  <circle cx="9" cy={ROW / 2} r="3.5" fill={m === null ? 'var(--accent)' : laneColor(m)}>
                    <title>{mainTip(c)}</title>
                  </circle>
                {/if}
              </svg>
              <span class="subject ellipsis" class:dim={c.parents.length > 1}>{c.subject}</span>
              <span class="refs" title={labelsTip(ls)}>
                {#each ls as l}
                  {@const refs = labelRefs(l)}
                  <!-- svelte-ignore a11y_no_static_element_interactions -->
                  <span
                    class="rlabel"
                    class:current={l.current}
                    ondblclick={() => labelCheckout(l, c.hash)}
                    oncontextmenu={(e) => labelMenu(refs, e, c)}
                  >
                    <RefIcons refs={stackOf(refs, l.current)} />{labelText(l)}
                  </span>
                {/each}
              </span>
              <span class="c-author ellipsis muted">{c.author}</span>
              <span class="c-date ellipsis muted">{fmtDate(c.time)}</span>
              {#if shownCols.includes('hash')}<span class="c-hash mono dim">{short(c.hash)}</span>{/if}
            </div>
          {/each}
        </div>
        {#if loading && !commits.length}<div class="empty">{t('common.loading')}</div>{/if}
      </div>
    </div>
    <CommitDetails
      bind:this={commitDetails}
      {below}
      maxHeight={mainH ? mainH - LIST_MIN_H : Infinity}
      {detail}
      refs={detailRefs}
      {active}
      openPath={diffFile?.path ?? null}
      onSelect={(hash) => select(hash)}
      onOpenFile={openFile}
      onFileMenu={fileMenu}
      onLabelCheckout={labelCheckout}
      onLabelMenu={(refs, e) => labelMenu(refs, e)}
    />
  </div>
</div>

{#if diffFile}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="modal-back" onclick={(e) => e.target === e.currentTarget && (diffFile = null)}>
    <div class="modal">
      <div class="modal-head row">
        <span class="grow ellipsis">
          <b>{diffFile.path}</b> <span class="dim">· {short(detail?.hash ?? '')} {detail?.message.split('\n')[0]}</span>
        </span>
        <button class="flat" onclick={() => stepFile(-1)} title={t('log.previousFile')}><Icon name="previous" /></button>
        <button class="flat" onclick={() => stepFile(1)} title={t('log.nextFile')}><Icon name="next" /></button>
        <button class="flat" onclick={() => (diffFile = null)} title={t('common.close')}><Icon name="close" /></button>
      </div>
      <div class="modal-body">
        <DiffView
          diff={fileDiff}
          mode="readonly"
          title={fileLabel(diffFile)}
          blameSides={detail && repo() ? commitFileSides(repo()!, diffFile, detail.hash, detail.parents) : undefined}
          editFile={repo() ? { repo: repo()!, path: diffFile.path } : null}
        />
      </div>
    </div>
  </div>
{/if}

<svelte:window onkeydown={onWindowKey} />

<style>
  .logview {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
  }
  .main.below {
    flex-direction: column;
  }
  .center {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg2);
  }
  .filters {
    flex-wrap: wrap;
    padding: 6px;
    gap: 6px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
  /* In a narrow window the User and Path boxes give up width first, and no box or the branch chip goes
     below a readable size (with fixed widths, the Text box and the chip were squeezed to a few pixels). */
  .f-text {
    flex: 4 1 80px;
    min-width: 80px;
  }
  .f-user {
    flex: 2 1 60px;
    min-width: 60px;
    max-width: 130px;
  }
  .f-path {
    flex: 2 1 70px;
    min-width: 70px;
    max-width: 170px;
  }
  .first-parent {
    gap: 4px;
    white-space: nowrap;
    font-size: 12px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    background: var(--sel);
    border-radius: 10px;
    padding: 0 0 0 8px;
    font-size: 12px;
    white-space: nowrap;
    max-width: 260px;
    min-width: 110px;
  }
  .chip .x {
    flex: none;
    --icon-size: 12px;
  }
  .thead {
    font-size: 11.5px;
    color: var(--fg3);
    padding: 3px 8px 3px 0;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  .scroller {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    outline: none;
    position: relative;
  }
  .crow {
    position: absolute;
    left: 0;
    right: 0;
    height: 24px;
    padding-right: 8px;
    gap: 6px;
    white-space: nowrap;
  }
  .crow:hover {
    background: var(--hover);
  }
  .crow.sel {
    background: var(--sel-inactive);
  }
  .scroller:focus .crow.sel {
    background: var(--sel);
  }
  .graph,
  .th-graph {
    flex: none;
  }
  .graph path {
    fill: none;
    stroke-width: 1.6;
  }
  .subject {
    flex: 1 1 0;
    min-width: 90px;
  }
  .refs {
    display: flex;
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    mask-image: linear-gradient(to right, #000 85%, transparent);
  }
  .refs .rlabel {
    flex: none;
  }
  /* labels before the message: only the graph stays in front of them */
  .labels-first :is(.graph, .th-graph) {
    order: -2;
  }
  .labels-first .refs {
    order: -1;
  }
  /* a branch or tag: its tag icon(s) and name, as IntelliJ IDEA's (the colour is in the icons) */
  .rlabel {
    display: inline-flex;
    align-items: center;
    margin-right: 10px;
    white-space: nowrap;
    color: var(--fg2);
    --ref-icon: 15px;
  }
  .c-author {
    width: var(--w-author, 130px);
    flex: none;
  }
  .c-date {
    width: var(--w-date, 140px);
    flex: none;
  }
  .c-hash {
    width: var(--w-hash, 70px);
    flex: none;
  }
  .th {
    position: relative;
    overflow: visible;
    white-space: nowrap;
  }
  .col-grip {
    position: absolute;
    top: -3px;
    bottom: -3px;
    left: -7px;
    width: 8px;
    cursor: col-resize;
  }
  .col-grip::after {
    content: '';
    position: absolute;
    top: 3px;
    bottom: 3px;
    left: 3px;
    width: 1px;
    background: var(--border);
  }
  .col-grip:hover::after {
    background: var(--accent);
    width: 2px;
  }
  .modal-body {
    flex: 1;
    min-height: 0;
  }
</style>
