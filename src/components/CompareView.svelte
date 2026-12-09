<script lang="ts">
  import { untrack } from 'svelte'
  import { api, type ChangedFile, type Commit, type CompareCommits, type CompareFiles, type CompareMode, type FileDiff } from '../lib/api'
  import { app, short, fmtDate, showMenu, revLabel, closeCompare, toast, viewedKey, loadViewed, saveViewed, type CompareTarget } from '../lib/store.svelte'
  import { showInLog, annotate, reviewWorktree } from '../lib/actions'
  import { splitter, sizeStore, copyText } from '../lib/ui'
  import DiffView from './DiffView.svelte'
  import ChangedFiles from './ChangedFiles.svelte'
  import RefPicker from './RefPicker.svelte'

  // The Compare tab: A ↔ B from app.compare (see openCompare). Read-only. Files can be marked as
  // viewed (Review Changes): n / p open the next / previous file not viewed yet, v toggles the mark.

  const leftW = sizeStore('compare.left', 400)
  const topH = sizeStore('compare.commits', 220)
  let left = $state(leftW.get())
  let top = $state(topH.get())
  let s0 = 0

  let commits = $state.raw<CompareCommits | null>(null)
  let files = $state.raw<CompareFiles | null>(null)
  let commitsError = $state<string | null>(null)
  let filesError = $state<string | null>(null)
  let loading = $state(false)
  let tab = $state<'b' | 'a'>('b')
  let file = $state<ChangedFile | null>(null)
  let diff = $state<FileDiff | null>(null)

  const t = $derived(app.compare)

  // ───── loading ─────
  let req = 0
  let shown = ''
  let loadedAt = 0
  const keyOf = (c: CompareTarget) => `${c.repo}\0${c.a}\0${c.b}\0${c.mode}`
  $effect(() => {
    const c = app.compare
    if (!c) return
    c.repo
    c.a
    c.b
    c.mode
    // branch names may now point elsewhere; the working tree changes when files do
    app.refsToken
    if (c.b === null) app.treeToken
    // the same comparison again at most once a second (against the working tree it runs several
    // git calls, and an editor or agent may save files many times a second)
    const next = { ...c }
    const wait = keyOf(next) === shown ? Math.max(0, loadedAt + 1000 - Date.now()) : 0
    const timer = setTimeout(() => {
      loadedAt = Date.now()
      load(next)
    }, wait)
    return () => clearTimeout(timer)
  })

  async function load(c: CompareTarget) {
    const key = keyOf(c)
    const fresh = key !== shown
    const id = ++req
    if (fresh) {
      shown = key
      loading = true
    }
    const [cr, fr] = await Promise.allSettled([api.compareCommits(c.repo, c.a, c.b), api.compareFiles(c.repo, c.a, c.b, c.mode)])
    if (id !== req) return
    loading = false
    commits = cr.status === 'fulfilled' ? cr.value : null
    commitsError = cr.status === 'rejected' ? String(cr.reason) : null
    files = fr.status === 'fulfilled' ? fr.value : null
    filesError = fr.status === 'rejected' ? String(fr.reason) : null
    if (fresh && commits && !commits.onlyB.length && commits.onlyA.length) tab = 'a'
    else if (fresh) tab = 'b'
    // keep the open file if it is still part of the comparison
    const same = file && files?.files.find((f) => f.path === file!.path)
    if (same) openFile(same, !fresh)
    else {
      file = null
      diff = null
    }
  }

  let diffReq = 0
  async function openFile(f: ChangedFile, quiet = false) {
    const c = app.compare
    const fs = files
    if (!c || !fs) return
    if (!quiet || file?.path !== f.path) diff = null
    file = f
    const id = ++diffReq
    try {
      // the sides the list was made from, so the diff matches it even if refs moved
      const d = await api.compareFileDiff(c.repo, fs.base, fs.b, f.path, f.origPath)
      if (id === diffReq) diff = d
    } catch (e) {
      if (id === diffReq) diff = { header: [], hunks: [], binary: false, tooLarge: false, untracked: false, fingerprint: '', note: String(e) }
    }
  }

  // ───── header ─────
  function setMode(m: CompareMode) {
    if (app.compare) app.compare.mode = m
  }
  function swap() {
    const c = app.compare
    if (!c || c.b === null) return
    ;[c.a, c.b] = [c.b, c.a]
  }

  const aName = $derived(t ? revLabel(t.a) : '')
  // the commits of the working tree are HEAD's
  const bName = $derived(t ? (t.b === null ? 'HEAD' : revLabel(t.b)) : '')
  const identical = $derived(!!t && t.b !== null && !!commits && commits.a === commits.b)
  const notes = $derived.by(() => {
    const n: string[] = []
    if (ownBase) n.push(ownBase)
    if (identical) n.push(`${aName} and ${bName} point to the same commit (${short(commits!.a)}): there is nothing to compare.`)
    if (files?.note) n.push(files.note)
    if (!identical && t?.mode === 'merge-base' && files?.mode === 'merge-base' && commits && !commits.onlyB.length && commits.onlyA.length && t.b !== null)
      n.push(`${bName} is already contained in ${aName}, so it adds nothing since the merge base. Switch to Direct diff to see how the two differ.`)
    return n
  })
  const filesTitle = $derived(
    !files ? 'Changed files' : files.mode === 'merge-base' ? `Changes since merge base ${short(files.base)}` : 'Changed files (direct diff)',
  )

  // ───── commits ─────
  const list = $derived((tab === 'b' ? commits?.onlyB : commits?.onlyA) ?? [])
  const more = $derived(!!commits && (tab === 'b' ? commits.moreB : commits.moreA))
  const count = (v: Commit[] | undefined, more: boolean | undefined) => (v ? `${v.length}${more ? '+' : ''}` : '…')

  function commitMenu(c: Commit, e: MouseEvent) {
    showMenu(e, [
      { label: 'Show in Log', action: () => showInLog(c.hash) },
      '-',
      { label: 'Copy Revision Number', action: () => copyText(c.hash) },
      { label: 'Copy Subject', action: () => copyText(c.subject) },
    ])
  }

  // ───── viewed marks (see loadViewed) ─────
  let changesList = $state<ChangedFiles>()
  const vKey = $derived(t ? viewedKey(t.repo, t.a, t.b) : '')
  let marks = $state.raw<Record<string, string>>({})
  $effect(() => {
    const k = vKey
    untrack(() => (marks = k ? loadViewed(k) : {}))
  })
  // a mark counts while the file's change is still the one that was marked
  const viewed = $derived(new Set((files?.files ?? []).filter((f) => f.fingerprint !== undefined && marks[f.path] === f.fingerprint).map((f) => f.path)))
  function setViewed(f: ChangedFile, on: boolean) {
    const c = app.compare
    if (!c || !files) return
    const next: Record<string, string> = {}
    for (const x of files.files) if (viewed.has(x.path)) next[x.path] = x.fingerprint ?? ''
    if (on) next[f.path] = f.fingerprint ?? ''
    else delete next[f.path]
    marks = next
    saveViewed(viewedKey(c.repo, c.a, c.b), c.repo, next)
  }
  function onKey(e: KeyboardEvent) {
    if (app.view !== 'compare' || app.dialog || app.menu || app.mergeFile || app.rebase || app.branchesOpen) return
    if (e.metaKey || e.ctrlKey || e.altKey) return
    const el = e.target as HTMLElement | null
    const typing = el instanceof HTMLInputElement ? el.type !== 'checkbox' : !!el && (el.isContentEditable || ['TEXTAREA', 'SELECT'].includes(el.tagName))
    if (typing) return
    const k = e.key.toLowerCase()
    if (k === 'n' || k === 'p') {
      e.preventDefault()
      if (!changesList?.step(k === 'n' ? 1 : -1, true) && files?.files.length)
        toast('info', viewed.size === files.files.length ? 'All files are viewed' : `No unviewed file ${k === 'n' ? 'after' : 'before'} this one`)
    } else if (k === 'v' && file) {
      e.preventDefault()
      setViewed(file, !viewed.has(file.path))
    }
  }

  // the branch checked out here is A itself (or A is its remote counterpart): only its own new work shows
  const ownBase = $derived.by(() => {
    const br = app.status?.branch
    if (!t || t.b !== null || !br) return null
    const remote = app.branches.some((b) => b.kind === 'remote' && b.name === t.a)
    const local = remote ? t.a.split('/').slice(1).join('/') : t.a
    if (local !== br) return null
    return remote
      ? `${br} is the base branch itself: this shows what it has that ${t.a} doesn't (unpushed commits) and its uncommitted changes.`
      : `${br} is the base branch itself: this shows only its uncommitted changes.`
  })

  // ───── files ─────
  function annotateFile(f: ChangedFile) {
    // B's version of the file: at B's commit, or the working tree
    if (files && f.status !== 'D') annotate(f.path, files.b)
  }
  function showHistory(path: string) {
    app.logFilter = { branch: null, path }
    app.view = 'log'
  }
  function fileMenu(f: ChangedFile, e: MouseEvent) {
    showMenu(e, [
      { label: 'Show Diff', action: () => openFile(f) },
      { label: files?.b ? `Annotate at ${revLabel(t?.b ?? files.b)}` : 'Annotate', disabled: f.status === 'D', action: () => annotateFile(f) },
      { label: 'Show History', disabled: f.status === '?', action: () => showHistory(f.path) },
      '-',
      { label: 'Copy Path', action: () => copyText(f.path) },
    ])
  }
</script>

<svelte:window onkeydown={onKey} />

{#if t}
  <div class="compare">
    <div class="bar row">
      <RefPicker prefix="A" value={t.a} onPick={(v) => v !== null && app.compare && (app.compare.a = v)} />
      <button class="flat" onclick={swap} disabled={t.b === null} title={t.b === null ? 'The working tree can only be B' : 'Swap A and B'}>⇄</button>
      <RefPicker prefix="B" value={t.b} worktree onPick={(v) => app.compare && (app.compare.b = v)} />
      <div class="seg">
        <button class:on={t.mode === 'merge-base'} onclick={() => setMode('merge-base')} title="What B adds since it forked from A (git diff A...B): for reviewing a branch">Changes since merge base</button>
        <button class:on={t.mode === 'direct'} onclick={() => setMode('direct')} title="Everything that differs between A and B (git diff A B)">Direct diff</button>
      </div>
      <span class="grow"></span>
      {#if loading}<span class="dim small">Comparing…</span>{/if}
      {#if files?.mergeBase && files.mode === 'merge-base'}
        <span class="dim small" title="Merge base (common ancestor) of A and B: {files.mergeBase}">merge base <span class="mono">{short(files.mergeBase)}</span></span>
      {/if}
      <button class="flat" onclick={() => reviewWorktree(t.repo)} title="Review Changes: the base branch (A) against this checkout's working tree (B), since the merge base">Review</button>
      <button class="flat" onclick={closeCompare} title="Close">✕</button>
    </div>
    {#each notes as n}<div class="note">{n}</div>{/each}

    <div class="body">
      <div class="left" style="width:{left}px">
        <div class="commits" style="height:{top}px">
          <div class="ctabs row">
            <button class:on={tab === 'b'} onclick={() => (tab = 'b')} title="Commits in {bName} that are not in {aName}">
              <span class="ellipsis">In {bName}, not {aName}</span> <span class="badge">{count(commits?.onlyB, commits?.moreB)}</span>
            </button>
            <button class:on={tab === 'a'} onclick={() => (tab = 'a')} title="Commits in {aName} that are not in {bName}">
              <span class="ellipsis">In {aName}, not {bName}</span> <span class="badge">{count(commits?.onlyA, commits?.moreA)}</span>
            </button>
          </div>
          <div class="clist">
            {#if commitsError}
              <div class="empty">{commitsError}</div>
            {:else if commits && !list.length}
              <div class="empty">No commits</div>
            {/if}
            {#each list as c (c.hash)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <div class="crow row" onclick={() => showInLog(c.hash)} oncontextmenu={(e) => commitMenu(c, e)} title={`${c.subject}\n${short(c.hash)} · ${c.author} · ${fmtDate(c.time)}\n\nClick to show in the Log`}>
                <span class="subject ellipsis grow" class:dim={c.parents.length > 1}>{c.subject}</span>
                {#each c.refs.slice(0, 2) as r}<span class="ref {r.kind}" class:current={r.current}>{r.name}</span>{/each}
                <span class="muted ellipsis author">{c.author}</span>
                <span class="muted date">{fmtDate(c.time)}</span>
                <span class="mono dim">{short(c.hash)}</span>
              </div>
            {/each}
            {#if more}<div class="dim small pad">Only the newest {list.length.toLocaleString()} commits are listed.</div>{/if}
          </div>
        </div>
        <div class="splitter h" use:splitter={{ onStart: () => (s0 = top), onDelta: (_dx, dy) => { top = Math.max(70, Math.min(800, s0 + dy)); topH.set(top) } }}></div>
        <div class="files">
          {#if filesError}
            <div class="empty">{filesError}</div>
          {:else}
            <ChangedFiles
              bind:this={changesList}
              files={files?.files ?? []}
              {viewed}
              onViewed={setViewed}
              selected={file?.path ?? null}
              onOpen={(f) => openFile(f)}
              onMenu={fileMenu}
              title={filesTitle}
              empty={files ? (identical ? 'Same commit' : 'No differences') : loading ? 'Comparing…' : ''}
            />
          {/if}
        </div>
      </div>
      <div class="splitter" use:splitter={{ onStart: () => (s0 = left), onDelta: (dx) => { left = Math.max(260, Math.min(900, s0 + dx)); leftW.set(left) } }}></div>
      <div class="right">
        <DiffView
          {diff}
          mode="readonly"
          title={file ? (file.origPath ? `${file.origPath} → ${file.path}` : file.path) : ''}
          onAnnotate={file && file.status !== 'D' ? () => annotateFile(file!) : undefined}
        />
      </div>
    </div>
  </div>
{/if}

<style>
  .compare {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg2);
  }
  .bar {
    gap: 6px;
    padding: 4px 8px;
    min-height: 36px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  .seg {
    display: flex;
    margin-left: 8px;
  }
  .seg button {
    border-radius: 0;
    padding: 2px 8px;
    font-size: 12px;
  }
  .seg button:first-child {
    border-radius: 4px 0 0 4px;
  }
  .seg button:last-child {
    border-radius: 0 4px 4px 0;
    border-left: none;
  }
  .seg button.on {
    background: var(--sel);
  }
  .small {
    font-size: 11.5px;
  }
  .note {
    padding: 5px 12px;
    font-size: 12px;
    color: var(--fg2);
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .left {
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--panel);
  }
  .commits {
    flex: none;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .ctabs {
    gap: 2px;
    padding: 4px 6px;
    border-bottom: 1px solid var(--border);
  }
  .ctabs button {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    max-width: 50%;
    background: none;
    border-color: transparent;
    padding: 2px 8px;
    font-size: 12px;
  }
  .ctabs button:hover {
    background: var(--hover);
  }
  .ctabs button.on {
    background: var(--sel);
  }
  .clist {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .crow {
    height: 22px;
    padding: 0 8px;
    gap: 6px;
    cursor: pointer;
    white-space: nowrap;
    font-size: 12.5px;
  }
  .crow:hover {
    background: var(--hover);
  }
  .crow .ref {
    flex: none;
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .author {
    flex: none;
    max-width: 90px;
  }
  .date {
    flex: none;
    font-size: 11.5px;
  }
  .pad {
    padding: 6px 10px;
  }
  .files {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .right {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
</style>
