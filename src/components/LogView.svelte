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
    type ContainingBranches,
    type IssueLinks,
  } from '../lib/api'
  import { app, overlayOpen, repo, op, showMenu, setCopySource, saveConfig, toast, type MenuItem } from '../lib/store.svelte'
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
    otherWorktree,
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
  import { chosenBase, trackerLink } from '../lib/repoConfig'
  import { newWorktree } from '../lib/worktreeActions'
  import { commitMenuRefs, nestIfMore } from '../lib/commitMenu'
  import { splitter, sizeStore, copyText, splitRemote, fmtDate, short, mod, isModKey } from '../lib/ui'
  import { fileLabel } from '../lib/paths'
  import { resizable } from '../lib/resizable.svelte'
  import { toggleRef, existingRefs, clickSelection, jumpKeepsSet, type TreeSelection } from '../lib/branchSet'
  import { untrack } from 'svelte'
  import { folderRows, type FolderRow } from '../lib/branchFolders'
  import { t } from '../lib/i18n'
  import { linkify } from '../lib/links'
  import { rowLabels, labelText, labelRefs, type RowLabel } from '../lib/refLabels'
  import type { RefKind } from '../lib/bindings/RefKind'
  import DiffView from './DiffView.svelte'
  import RefIcons from './RefIcons.svelte'
  import ChangedFiles from './ChangedFiles.svelte'

  // false while another tab is shown: the Log stays mounted (hidden) so coming back doesn't load it again
  let { active }: { active: boolean } = $props()

  const ROW = 24
  /** how much further in a folder's branches start in the branch tree (px) */
  const DIR_INDENT = 14
  const LANE = 14
  /** a commit's dot tooltip, by its main color (see mainColor) */
  const mainTip = (c: Commit) => {
    const m = mainColor(c)
    return t(m === LOCAL_MAIN ? 'log.inLocalMainOnly' : m === MAIN ? 'log.inMain' : 'log.notInMain')
  }

  const tree = resizable('log.tree', 220, 140, 500)
  // the splitter is on the details panel's left edge: dragging left grows it
  const details = resizable('log.details', 330, 240, 800, { invert: true })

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
  /** where #123 / !123 link to in this repository (its remote's site); read once per repository */
  let issueLinks = $state.raw<{ repo: string; links: IssueLinks } | null>(null)
  $effect(() => {
    const r = repo()
    if (!r || issueLinks?.repo === r) return
    api.issueLinks(r).then(
      (links) => repo() === r && (issueLinks = { repo: r, links }),
      () => {},
    )
  })
  /** the details' message, with its web addresses, issue numbers and tracker references as links */
  const messageParts = $derived(
    detail ? linkify(detail.message, issueLinks?.repo === repo() ? issueLinks.links : null, trackerLink(repo())) : [],
  )
  const openLink = (url: string) => api.openUrl(url).catch((err) => toast('error', String(err)))
  /** A message link opens in the browser on a left or middle click, never in the app's own window. */
  function linkClick(e: MouseEvent, url: string) {
    e.preventDefault()
    if (e.button <= 1) openLink(url)
  }
  function linkMenu(url: string, e: MouseEvent) {
    showMenu(e, [
      { label: t('log.openLink'), action: () => openLink(url) },
      { label: t('log.copyLink'), action: () => copyText(url) },
    ])
  }
  // the log row can only show the labels that fit; the details list them all (from the loaded rows, so
  // they follow ref moves; a commit outside the loaded rows shows none)
  const detailRefs = $derived.by(() => {
    const h = detail?.hash
    return h ? (commits.find((c) => c.hash === h)?.refs ?? []) : []
  })
  /** the branches whose history includes the selected commit (b null: still looking, or it failed) */
  let contains = $state.raw<{ hash: string; b: ContainingBranches | null; failed?: boolean } | null>(null)
  const CONTAINS_SHOWN = 20
  const containsAll = $derived<{ n: string; kind: RefKind }[]>(
    contains?.b
      ? [...contains.b.local.map((n) => ({ n, kind: 'local' as const })), ...contains.b.remote.map((n) => ({ n, kind: 'remote' as const }))]
      : [],
  )
  // asked apart from the details (it can take a while without a commit-graph file), and again when
  // refs move; while the Log is hidden, not until it is shown again
  const detailHash = $derived(detail?.hash)
  let containsKey = '' // the last query's repo, commit and refs; a reply to an older one is dropped
  $effect(() => {
    const h = detailHash
    const r = repo()
    const key = `${r}\0${h}\0${app.refsToken}`
    if (!h || !r) {
      contains = null
      containsKey = ''
      return
    }
    if (!active || key === containsKey) return
    containsKey = key
    if (untrack(() => contains)?.hash !== h) contains = { hash: h, b: null }
    api.containingBranches(r, h).then(
      (b) => containsKey === key && (contains = { hash: h, b }),
      () => containsKey === key && (contains = { hash: h, b: null, failed: true }),
    )
  })
  let treeFilter = $state('')
  let collapsed = $state<Record<string, boolean>>({ tags: true })
  // a remote with hundreds of branches starts folded (until opened, or a filter narrows it)
  const remoteFolded = (name: string, n: number) => collapsed['r:' + name] ?? n > 200

  let scroller = $state<HTMLDivElement>()
  let scrollTop = $state(0)
  let viewH = $state(600)

  let diffFile = $state<ChangedFile | null>(null)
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
  let fileList = $state<ChangedFiles>()
  let fileDiff = $state.raw<FileDiff | null>(null) // only replaced; large diffs would be proxied line by line

  // ───── column widths ─────
  // 0 = auto: fit the content of the loaded commits. Dragging a header edge pins a width; double-click returns to auto.
  type Col = 'author' | 'date' | 'hash'
  const COLS: Col[] = ['author', 'date', 'hash']
  const COL_MIN = 36
  const COL_MAX: Record<Col, number> = { author: 320, date: 260, hash: 160 }
  const colStores = { author: sizeStore('log.col.author', 0), date: sizeStore('log.col.date', 0), hash: sizeStore('log.col.hash', 0) }
  let colW = $state<Record<Col, number>>({ author: colStores.author.get(), date: colStores.date.get(), hash: colStores.hash.get() })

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

  const autoW = $derived.by((): Record<Col, number> => {
    if (!fonts.ui) return { author: 130, date: 140, hash: 70 } // wait for the real font
    let a = 0
    let d = 0
    const seen = new Set<string>()
    for (const c of commits) {
      if (seen.has(c.author)) continue
      seen.add(c.author)
      a = Math.max(a, measure(c.author))
    }
    // dates share a handful of formats: a sample is enough and avoids formatting thousands of timestamps
    const step = Math.max(1, Math.floor(commits.length / 400))
    for (let i = 0; i < commits.length; i += step) d = Math.max(d, measure(fmtDate(commits[i].time)))
    const h = commits.length ? measure(short(commits[0].hash), 'mono') : 0
    const fit = (v: number, col: Col, fallback: number) => (v ? Math.min(COL_MAX[col], Math.max(COL_MIN, v + 6)) : fallback)
    return { author: fit(a, 'author', 130), date: fit(d, 'date', 140), hash: fit(h, 'hash', 70) }
  })
  const colWidth = (col: Col) => colW[col] || autoW[col]

  // Fit everything into the panel so nothing overlaps: the graph may take at most 40% of the room left after
  // the subject's minimum, and the fixed columns shrink proportionally (and ellipsize) when they don't fit.
  const SUBJ_MIN = 90 // keep in sync with .subject min-width
  const ROW_CHROME = 5 * 6 + 8 // 5 flex gaps + right padding
  let centerW = $state(0)
  const layout = $derived.by(() => {
    const room = Math.max(0, centerW - ROW_CHROME - SUBJ_MIN)
    const graphShown = centerW ? Math.min(graphW, Math.max(40, Math.floor(room * 0.4))) : graphW
    const want = COLS.map(colWidth)
    const total = want.reduce((a, b) => a + b, 0)
    const budget = room - graphShown
    const k = centerW && total > budget ? Math.max(0, budget) / total : 1
    const cols = Object.fromEntries(COLS.map((c, i) => [c, Math.max(24, Math.floor(want[i] * k))])) as Record<Col, number>
    return { graph: graphShown, cols }
  })
  const colStyle = $derived(COLS.map((col) => `--w-${col}:${layout.cols[col]}px`).join(';'))

  let c0 = 0
  function colDrag(col: Col) {
    return {
      onStart: () => (c0 = layout.cols[col]),
      // the handle sits on the column's left edge: dragging left widens it
      onDelta: (dx: number) => {
        colW[col] = Math.round(Math.max(COL_MIN, Math.min(600, c0 - dx)))
        colStores[col].set(colW[col])
      },
    }
  }
  function colAuto(col: Col) {
    colW[col] = 0
    colStores[col].set(0)
  }

  const filtered = $derived(!!(app.logFilter.author.trim() || app.logFilter.text.trim() || app.logFilter.path.trim()))
  const graphW = $derived(filtered ? 18 : Math.min(Math.max(...graph.slice(0, 2000).map((g) => g.width), 1) * LANE + 8, 260))

  // ───── loading ─────
  // A background reload (refs moved: commit, fetch…) loads as many pages as reach the selection and the
  // bottom of the view, so both stay put, if those are within the first KEEP_PAGES pages; further down it
  // loads one page and goes back to the top (reading thousands of commits again on every fetch is slow).
  const KEEP_PAGES = 2
  let reqId = 0
  let keepLoaded = false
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
    const id = ++reqId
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
      if (id !== reqId) return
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
      if (id === reqId) {
        error = String(e)
        commits = []
        graph = []
      }
    } finally {
      if (id === reqId) {
        loading = false
        if (reset) settled = true
      }
    }
  }

  // Show in Log: select the commit once the list for the current filters is loaded;
  // if it isn't among the loaded commits, filter on its ref (it is then the first row)
  let settled = $state(false)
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
  let jumpReq = 0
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
    const id = ++jumpReq
    // a reload or another page that started meanwhile (filters, refs, scrolling) made the answer stale:
    // the effect runs the step again after it
    const still = () => id === jumpReq && jump === want && idle()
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
    reqId++
    detailReq++
    fileReq++
    jumpReq++
    jump = null
    picked = null
    treeSel = { refs: [], anchor: null }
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

  let detailReq = 0
  let detailTimer: ReturnType<typeof setTimeout> | undefined
  /** `wait` (ms): load the details only if no other commit is selected meanwhile (key repeat) */
  async function select(hash: string, keepMarked = false, wait = 0) {
    selected = hash
    if (!keepMarked) {
      marked = [hash]
      anchor = hash
    }
    const r = repo()
    if (!r) return
    const id = ++detailReq
    clearTimeout(detailTimer)
    if (wait) {
      await new Promise((res) => (detailTimer = setTimeout(res, wait)))
      if (id !== detailReq) return
    }
    try {
      const d = await api.commitDetail(r, hash)
      if (id === detailReq) detail = d
    } catch (e) {
      if (id === detailReq) detail = null
    }
  }

  function clickRow(c: Commit, idx: number, e: MouseEvent) {
    if (mod(e)) {
      if (markedSet.has(c.hash) && marked.length > 1) {
        marked = marked.filter((h) => h !== c.hash)
        if (selected === c.hash) select(marked[marked.length - 1], true)
      } else {
        marked = [...marked, c.hash]
        select(c.hash, true)
      }
      anchor = c.hash
    } else if (e.shiftKey && anchor) {
      const a = commits.findIndex((x) => x.hash === anchor)
      if (a < 0) return select(c.hash)
      marked = commits.slice(Math.min(a, idx), Math.max(a, idx) + 1).map((x) => x.hash)
      select(c.hash, true)
    } else select(c.hash)
  }

  /** a newer file (or commit, or repository) wins over a slower diff still loading */
  let fileReq = 0
  async function openFile(f: ChangedFile) {
    const r = repo()
    if (!r || !detail) return
    diffFile = f
    fileDiff = null
    const id = ++fileReq
    try {
      const d = await api.commitFileDiff(r, detail.hash, detail.parents, f.path, f.origPath)
      if (id === fileReq) fileDiff = d
    } catch (e) {
      if (id === fileReq) fileDiff = noteDiff(String(e))
    }
  }
  function stepFile(d: number) {
    if (detail && diffFile) fileList?.step(d)
  }

  // ───── virtual list ─────
  const start = $derived(Math.max(0, Math.floor(scrollTop / ROW) - 10))
  const end = $derived(Math.min(commits.length, Math.ceil((scrollTop + viewH) / ROW) + 10))
  function onScroll() {
    if (!active) return
    scrollTop = scroller!.scrollTop
    if (!exhausted && !loading && scrollTop + viewH > commits.length * ROW - ROW * 30) load(false)
  }

  /** A cut-off subject gets its whole text as a tooltip (lib/tooltip.ts), one that fits gets none. Set as
   * the pointer comes over it: before the tooltip code, which listens on the document, reads the title. */
  function subjectTip(e: MouseEvent) {
    const el = e.currentTarget as HTMLElement
    if (el.scrollWidth > el.clientWidth) el.title = el.textContent ?? ''
    else el.removeAttribute('title')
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
  const x = (lane: number) => lane * LANE + LANE / 2 + 4
  /** lanes past the graph column's width aren't drawn: a repository with hundreds of stale branches
   * has hundreds of lanes passing every row, and the column shows at most 260 px of them */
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

  const refKind = (k: RefKind) =>
    t(({ head: 'log.refHead', local: 'log.refLocal', remote: 'log.refRemote', tag: 'log.refTag' } as const)[k])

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
  /** a label's tag icons, front first: the current branch (HEAD), then local branches, remote branches, tags (as IntelliJ IDEA) */
  const stackOrder: Record<RefKind, number> = { head: 0, local: 1, remote: 2, tag: 3 }
  const stackOf = (refs: Ref[], current: boolean) =>
    refs
      .map((r, i) => ({ kind: r.kind, current: i === 0 && current }))
      .sort((a, b) => +b.current - +a.current || stackOrder[a.kind] - stackOrder[b.kind])
  /** every branch and tag of a row, one line per kind (the labels' tag icons tell the kinds apart) */
  const labelsTip = (labels: RowLabel[]) => {
    const lines = new Map<string, string[]>()
    for (const l of labels) for (const x of [l, ...l.more]) (lines.get(x.group) ?? lines.set(x.group, []).get(x.group)!).push(labelText(x))
    return [...lines.values()].map((names) => names.join(', ')).join('\n')
  }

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

  // ───── branch tree ─────
  const tf = $derived(treeFilter.toLowerCase())
  const locals = $derived(app.branches.filter((b) => b.kind === 'local' && b.name.toLowerCase().includes(tf)))
  const remotesByName = $derived.by(() => {
    const m: Record<string, BranchInfo[]> = {}
    for (const b of app.branches) {
      if (b.kind !== 'remote' || !b.name.toLowerCase().includes(tf)) continue
      const r = splitRemote(b).remote
      ;(m[r] ??= []).push(b)
    }
    return m
  })
  const tags = $derived(app.branches.filter((b) => b.kind === 'tag' && b.name.toLowerCase().includes(tf)))

  // branches in folders by the `/` in their names. A folder starts closed, unless it holds the current
  // branch; a branch filter opens them all.
  const currentName = $derived(app.branches.find((b) => b.kind === 'local' && b.current)?.name ?? '')
  const dirKey = (section: string, path: string) => `d:${section}:${path}`
  const dirOpen = (section: string, path: string, holdsCurrent: boolean) => !!tf || !(collapsed[dirKey(section, path)] ?? !holdsCurrent)
  // (rows are built only for the sections and remotes that are open: a folded remote can hold thousands)
  const localRows = $derived(
    collapsed.local
      ? []
      : folderRows(
          locals,
          (b) => b.name,
          (p) => dirOpen('l', p, currentName.startsWith(p + '/')),
        ),
  )
  const remoteRows = $derived(
    Object.fromEntries(
      Object.entries(remotesByName).map(([r, list]) => [
        r,
        collapsed.remote || remoteFolded(r, list.length)
          ? []
          : folderRows(
              list,
              (b) => b.name.slice(r.length + 1),
              (p) => dirOpen('r:' + r, p, false),
            ),
      ]),
    ),
  )
  const leaves = (rows: FolderRow<BranchInfo>[]) => rows.flatMap((x) => (x.kind === 'leaf' ? [x.item] : []))

  // the branches and tags the tree shows, top to bottom (Shift-click selects a range of them)
  const treeOrder = $derived(
    [
      ...(collapsed.local ? [] : leaves(localRows)),
      ...(collapsed.remote
        ? []
        : Object.entries(remotesByName).flatMap(([r, list]) => (remoteFolded(r, list.length) ? [] : leaves(remoteRows[r])))),
      ...(collapsed.tags ? [] : tags),
    ].map((b) => b.full),
  )

  /** the set of branches the Log shows (see branchSet.ts) */
  function setBranches(refs: string[]) {
    jump = null
    picked = null
    app.logFilter.branches = refs
  }
  const shownSet = $derived(new Set(app.logFilter.branches))
  /** the one revision the Log shows, when it is one (Show in Log's ref, a branch for ⌘C) */
  const onlyShown = $derived(app.logFilter.branches.length === 1 ? app.logFilter.branches[0] : null)
  /** the branch filter as names, for its chip: the branches' short names, else as given (HEAD, a commit) */
  const shownNames = $derived(app.logFilter.branches.map((r) => app.branches.find((b) => b.full === r)?.name ?? r))
  /** the branches and tags selected in the tree (row highlight; the eyes show the set instead) */
  let treeSel = $state<TreeSelection>({ refs: [], anchor: null })
  const treeSelSet = $derived(new Set(treeSel.refs))
  /** the branch or tag (full name) last clicked in the tree: a click may jump instead of filtering, and ⌘C copies it */
  let picked: string | null = null
  /** a single click on a branch or tag selects it and does as set in Settings (double-click checks out
   * either way); ⌘/Ctrl-click and Shift-click only select, for "Show in Log Only" */
  function clickTree(b: BranchInfo, e: MouseEvent) {
    const how = mod(e) ? 'toggle' : e.shiftKey ? 'range' : 'plain'
    treeSel = clickSelection(treeSel, b.full, treeOrder, how)
    if (how === 'plain') {
      const mode = app.config.settings.treeClick
      if (mode === 'filter') setBranches([b.full])
      else if (mode === 'jump') jumpTo(b)
    }
    picked = b.full
  }
  /** ⌘C after clicking a commit copies its message (the one in the details panel when several are marked) */
  function commitCopy() {
    const c = commits.find((c) => c.hash === selected)
    return c && (() => copyCommitMessage(c, detail?.hash === c.hash ? detail.message : undefined))
  }
  /** ⌘C after clicking in the branch tree copies the branch or tag clicked, else the one filtered on
   * (HEAD: the current branch); not a commit hash that Show in Log filtered on */
  function treeCopyName() {
    const f = picked ?? onlyShown
    return f === 'HEAD' ? app.status?.branch : app.branches.find((b) => b.full === f)?.name
  }
  /** right-click on a branch of a multi-selection: "Show in Log Only" for all of them; on another
   * branch: it alone is selected, with its full menu */
  function treeMenu(b: BranchInfo, e: MouseEvent) {
    if (treeSel.refs.length > 1 && treeSelSet.has(b.full)) {
      // without the ones deleted since they were selected
      const refs = existingRefs(treeSel.refs, app.branches)
      return showMenu(e, [{ label: t('log.showInLogOnly'), action: () => setBranches(refs) }])
    }
    treeSel = { refs: [b.full], anchor: b.full }
    const log: MenuItem[] = [
      { label: t('log.jumpToBranchHead'), action: () => jumpTo(b) },
      { label: t('log.showInLogOnly'), action: () => setBranches([b.full]) },
    ]
    showMenu(e, b.kind === 'tag' ? tagMenuItems(b, log) : branchMenuItems(b, ['-', ...log]))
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

<!-- next to the base branch (BranchInfo.base): chosen with Use as Base Branch…, or found automatically
     (also while the chosen one is gone) -->
{#snippet baseMark(b: BranchInfo)}
  <span class="base-mark" title={t(chosenBase(repo()) === b.name ? 'log.baseTipChosen' : 'log.baseTip')}>{t('log.baseMark')}</span>
{/snippet}

<div class="logview">
  <!-- branch tree -->
  <div class="tree" style="width:{tree.size}px">
    <div class="tree-search"><input type="text" placeholder={t('log.filterBranches')} bind:value={treeFilter} spellcheck="false" /></div>
    <div class="tree-body" role="presentation" onpointerdown={(e) => setCopySource(treeCopyName, e)}>
      <!-- filter choices, not selectable: their highlight is the filter. HEAD (current) replaces the set of
           branches, and stays highlighted while eyes add branches to it -->
      <button class="node top" class:on={!app.logFilter.branches.length} onclick={() => setBranches([])}>{t('log.allBranches')}</button>
      <button class="node top" class:on={shownSet.has('HEAD')} onclick={() => setBranches(['HEAD'])}>{t('log.headCurrent')}</button>

      <!-- a branch's eye adds it to the set of branches the Log shows, or takes it out; shown on hover, and always on the branches in the set -->
      <!-- a folder of branches (`fix/…`); `base`: the padding of the section's branches -->
      {#snippet dir(row: Extract<FolderRow<BranchInfo>, { kind: 'dir' }>, section: string, base: number)}
        <button
          class="node leaf dir"
          style:padding-left="{base - 12 + row.depth * DIR_INDENT}px"
          onclick={() => (collapsed[dirKey(section, row.key)] = row.open)}
          title={row.key}
        >
          <span class="caret dim">{row.open ? '▾' : '▸'}</span><span class="ellipsis">🗀 {row.name}</span>
          <span class="dim">{row.count}</span>
        </button>
      {/snippet}
      {#snippet eye(b: BranchInfo)}
        {@const shown = shownSet.has(b.full)}
        <button
          class="flat eye"
          class:shown
          aria-pressed={shown}
          onclick={() => setBranches(toggleRef(app.logFilter.branches, b.full))}
          title={t(shown ? 'log.eyeHide' : 'log.eyeShow')}
        >
          <Icon name="eye" />
        </button>
      {/snippet}

      <button class="node head" onclick={() => (collapsed.local = !collapsed.local)}>
        {collapsed.local ? '▸' : '▾'}
        {t('log.local')} <span class="dim">{locals.length}</span>
      </button>
      {#if !collapsed.local}
        {#each localRows as row (row.key)}
          {#if row.kind === 'dir'}
            {@render dir(row, 'l', 22)}
          {:else}
            {@const b = row.item}
            <div class="leafrow">
              <button
                class="node leaf"
                style:padding-left="{22 + row.depth * DIR_INDENT}px"
                class:on={treeSelSet.has(b.full)}
                class:current={b.current}
                onclick={(e) => clickTree(b, e)}
                ondblclick={() => !b.current && checkout(b)}
                oncontextmenu={(e) => treeMenu(b, e)}
                title={(row.depth ? b.name + '\n' : '') +
                  (b.upstream ? t('log.tracks', { upstream: b.upstream }) : t('log.noUpstream')) +
                  (otherWorktree(b) ? '\n' + t('log.checkedOutInWorktreeLine', { worktree: b.worktree ?? '' }) : '')}
              >
                <span class="ellipsis grow">{b.current ? '◆ ' : ''}{row.name}</span>
                {#if b.base}{@render baseMark(b)}{/if}
                {#if otherWorktree(b)}<span class="wt" title={t('log.checkedOutInWorktree', { worktree: b.worktree ?? '' })}>⧉</span>{/if}
                {#if b.ahead}<span class="ab">↑{b.ahead}</span>{/if}
                {#if b.behind}<span class="ab">↓{b.behind}</span>{/if}
                {#if b.gone}<span class="dim small">{t('log.gone')}</span>{/if}
              </button>
              {@render eye(b)}
            </div>
          {/if}
        {/each}
      {/if}

      <button class="node head" onclick={() => (collapsed.remote = !collapsed.remote)}>
        {collapsed.remote ? '▸' : '▾'}
        {t('log.remote')}
      </button>
      {#if !collapsed.remote}
        {#each Object.entries(remotesByName) as [rname, list] (rname)}
          {@const folded = remoteFolded(rname, list.length)}
          <button class="node sub" onclick={() => (collapsed['r:' + rname] = !folded)}>
            {folded ? '▸' : '▾'}
            {rname} <span class="dim">{list.length}</span>
          </button>
          {#if !folded}
            {#each remoteRows[rname] as row (row.key)}
              {#if row.kind === 'dir'}
                {@render dir(row, 'r:' + rname, 34)}
              {:else}
                {@const b = row.item}
                <div class="leafrow">
                  <button
                    class="node leaf"
                    style:padding-left="{34 + row.depth * DIR_INDENT}px"
                    title={row.depth ? b.name : undefined}
                    class:on={treeSelSet.has(b.full)}
                    onclick={(e) => clickTree(b, e)}
                    ondblclick={() => checkout(b)}
                    oncontextmenu={(e) => treeMenu(b, e)}
                  >
                    <span class="ellipsis">{row.name}</span>
                    {#if b.base}{@render baseMark(b)}{/if}
                  </button>
                  {@render eye(b)}
                </div>
              {/if}
            {/each}
          {/if}
        {/each}
      {/if}

      <button class="node head" onclick={() => (collapsed.tags = !collapsed.tags)}>
        {collapsed.tags ? '▸' : '▾'}
        {t('log.tags')} <span class="dim">{tags.length}</span>
      </button>
      {#if !collapsed.tags}
        {#each tags as b (b.full)}
          <div class="leafrow">
            <button
              class="node leaf"
              class:on={treeSelSet.has(b.full)}
              onclick={(e) => clickTree(b, e)}
              oncontextmenu={(e) => treeMenu(b, e)}
            >
              <span class="ellipsis">{b.name}</span>
            </button>
            {@render eye(b)}
          </div>
        {/each}
      {/if}
    </div>
  </div>
  <div class="splitter" use:splitter={tree.drag}></div>

  <!-- commit table -->
  <div class="center" class:labels-first={app.config.settings.logLabelsFirst} style={colStyle} bind:clientWidth={centerW}>
    <div class="filters row">
      <input
        type="text"
        class="grow"
        placeholder={t('log.filterText')}
        bind:this={textFilter}
        bind:value={app.logFilter.text}
        spellcheck="false"
      />
      <input type="text" style="width:130px" placeholder={t('log.filterUser')} bind:value={app.logFilter.author} spellcheck="false" />
      <input type="text" style="width:170px" placeholder={t('log.filterPath')} bind:value={app.logFilter.path} spellcheck="false" />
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
      {#each COLS as col}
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
            onclick={(e) => clickRow(c, idx, e)}
            oncontextmenu={(e) => commitMenu(c, e)}
          >
            <svg class="graph" width={layout.graph} height={ROW}>
              {#if g && !filtered}
                {#each shownEdges(g.passes, (p) => Math.min(p.from, p.to)) as p}<path
                    d={curve(x(p.from), 0, x(p.to), ROW)}
                    stroke={laneColor(p.color)}
                  />{/each}
                {#each shownEdges(g.incoming, (p) => Math.min(p.from, g.col)) as p}<path
                    d={curve(x(p.from), 0, x(g.col), ROW / 2)}
                    stroke={laneColor(p.color)}
                  />{/each}
                {#each shownEdges(g.outgoing, (p) => Math.min(p.to, g.col)) as p}<path
                    d={curve(x(g.col), ROW / 2, x(p.to), ROW)}
                    stroke={laneColor(p.color)}
                  />{/each}
                <circle
                  cx={x(g.col)}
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
                <circle cx="9" cy={ROW / 2} r="3.5" fill={m === null ? 'var(--accent)' : laneColor(m)}><title>{mainTip(c)}</title></circle>
              {/if}
            </svg>
            <!-- svelte-ignore a11y_no_static_element_interactions, a11y_mouse_events_have_key_events -->
            <span class="subject ellipsis" class:dim={c.parents.length > 1} onmouseover={subjectTip}>{c.subject}</span>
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
            <span class="c-hash mono dim">{short(c.hash)}</span>
          </div>
        {/each}
      </div>
      {#if loading && !commits.length}<div class="empty">{t('common.loading')}</div>{/if}
    </div>
  </div>
  <div class="splitter" use:splitter={details.drag}></div>

  <!-- details -->
  <div class="details" style="width:{details.size}px">
    {#if detail}
      <ChangedFiles bind:this={fileList} files={detail.files} selected={diffFile?.path ?? null} onOpen={openFile} onMenu={fileMenu} />
      <div class="meta selectable">
        <div class="msg">
          {#each messageParts as part}{#if part.url}<a
                href={part.url}
                title={part.url}
                draggable="false"
                onclick={(e) => linkClick(e, part.url!)}
                onauxclick={(e) => linkClick(e, part.url!)}
                oncontextmenu={(e) => linkMenu(part.url!, e)}
              >
                {part.text}
              </a>{:else}{part.text}{/if}{/each}
        </div>
        <div class="kv">
          <span class="dim">{t('log.commit')}</span>
          <span class="mono">
            {detail.hash.slice(0, 12)} <button class="flat tiny" onclick={() => copyText(detail!.hash)}>{t('log.copyHash')}</button>
          </span>
          <span class="dim">{t('log.author')}</span><span>{detail.author} &lt;{detail.email}&gt;</span>
          <span class="dim">{t('log.date')}</span><span>{fmtDate(detail.authorTime)}</span>
          {#if detail.committer !== detail.author || detail.commitTime !== detail.authorTime}
            <span class="dim">{t('log.committer')}</span><span>
              {detail.committer} &lt;{detail.committerEmail}&gt;, {fmtDate(detail.commitTime)}
            </span>
          {/if}
          {#if detailRefs.length}
            <span class="dim">{t('log.refs')}</span>
            <span class="detail-refs">
              {#each detailRefs as r}
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <span
                  class="rlabel"
                  class:current={r.current}
                  ondblclick={() => labelCheckout(r, detail!.hash)}
                  oncontextmenu={(e) => labelMenu([r], e)}
                >
                  <RefIcons refs={[r]} />{r.name}
                </span>
              {/each}
            </span>
          {/if}
          <span class="dim" title={t('log.inBranchesTip')}>{t('log.inBranches')}</span>
          <span class="detail-refs">
            {#if contains?.failed}
              <span class="dim">{t('log.inBranchesFailed')}</span>
            {:else if !contains?.b}
              <span class="dim">{t('log.inBranchesLoading')}</span>
            {:else if !containsAll.length}
              <span class="dim">{t('log.inBranchesNone')}</span>
            {:else}
              {#each containsAll.slice(0, CONTAINS_SHOWN) as b (b.kind + b.n)}<span class="ref {b.kind}" title={refKind(b.kind)}>
                  {b.n}
                </span>{/each}
              {#if containsAll.length > CONTAINS_SHOWN}
                <span
                  class="dim"
                  title={containsAll
                    .slice(CONTAINS_SHOWN)
                    .map((b) => b.n)
                    .join('\n')}
                >
                  {t('log.inBranchesMore', { count: containsAll.length - CONTAINS_SHOWN })}
                </span>
              {/if}
            {/if}
          </span>
          {#if detail.parents.length}
            <span class="dim">{t('log.parents')}</span>
            <span>
              {#each detail.parents as p}<button class="flat tiny mono" onclick={() => select(p)}>{short(p)}</button>{/each}
            </span>
          {/if}
        </div>
      </div>
    {:else}
      <div class="empty">{t('log.selectCommit')}</div>
    {/if}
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
          blameSides={detail && repo()
            ? {
                old:
                  diffFile.status === 'A' || !detail.parents.length
                    ? null
                    : { repo: repo()!, path: diffFile.origPath ?? diffFile.path, rev: detail.parents[0] },
                new: diffFile.status === 'D' ? null : { repo: repo()!, path: diffFile.path, rev: detail.hash },
              }
            : undefined}
          editFile={repo() ? { repo: repo()!, path: diffFile.path } : null}
        />
      </div>
    </div>
  </div>
{/if}

<svelte:window onkeydown={onWindowKey} />

<style>
  .wt {
    color: var(--accent);
    font-size: 11px;
  }
  .logview {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .tree {
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    min-width: 0;
  }
  .tree-search {
    padding: 6px;
  }
  .tree-search input {
    width: 100%;
  }
  .tree-body {
    flex: 1;
    overflow-y: auto;
    padding: 0 4px 8px;
  }
  .node {
    display: flex;
    align-items: center;
    gap: 4px;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    border-radius: 4px;
    padding: 2px 6px;
    height: 22px;
  }
  .node:hover {
    background: var(--hover);
  }
  .node.on {
    background: var(--sel);
  }
  .node.head {
    font-weight: 600;
    margin-top: 6px;
    font-size: 12px;
  }
  .node.top {
    color: var(--fg2);
  }
  .node.sub {
    padding-left: 16px;
    font-size: 12.5px;
  }
  .node.leaf {
    padding-left: 22px;
    font-size: 12.5px;
  }
  .node.dir .caret {
    width: 10px;
    flex: none;
  }
  /* a branch row: the branch, and its eye over the right end */
  .leafrow {
    position: relative;
  }
  .leafrow .node {
    padding-right: 24px;
  }
  .eye {
    position: absolute;
    right: 2px;
    top: 2px;
    height: 18px;
    width: 20px;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg3);
    /* not visibility: a hidden button can't take the keyboard focus that shows it */
    opacity: 0;
    --icon-size: 14px;
  }
  .leafrow:hover .eye,
  .eye:focus-visible,
  .eye.shown {
    opacity: 1;
  }
  .eye.shown {
    color: var(--accent);
  }
  .node.current {
    color: var(--warn);
    font-weight: 600;
  }
  .ab {
    font-size: 11px;
    color: var(--accent);
  }
  .base-mark {
    flex: none;
    font-size: 10.5px;
    line-height: 1.3;
    color: var(--ok);
    border: 1px solid var(--ok);
    opacity: 0.85;
    border-radius: 3px;
    padding: 0 4px;
    margin-left: 6px;
  }
  .small {
    font-size: 11px;
  }
  .center {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg2);
  }
  .filters {
    padding: 6px;
    gap: 6px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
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
    min-width: 0;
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
  .details {
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    min-width: 0;
  }
  .meta {
    border-top: 1px solid var(--border);
    padding: 10px 12px;
    max-height: 50%;
    overflow-y: auto;
    flex: none;
  }
  .msg {
    white-space: pre-wrap;
    margin-bottom: 10px;
    word-break: break-word;
  }
  .msg a {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
  .kv {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 3px 10px;
    font-size: 12px;
  }
  .detail-refs {
    display: flex;
    flex-wrap: wrap;
    gap: 3px 0;
  }
  .detail-refs .rlabel {
    color: var(--fg);
  }
  .tiny {
    padding: 0 4px;
    font-size: 11px;
  }
  .modal-body {
    flex: 1;
    min-height: 0;
  }
</style>
