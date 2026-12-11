<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { api, type Blame, type BlameCommit, type CommitDetail } from '../lib/api'
  import { app, repo, showMenu, openInEditor, closeTab, type AnnotateTarget, type MenuItem } from '../lib/store.svelte'
  import { annotatePrevious, annotateBack, showInLog } from '../lib/actions'
  import { copyText, short, fmtDate, splitPath, maybeChanged } from '../lib/ui'

  const ROW = 18

  // raw: thousands of lines, only ever replaced
  let data = $state.raw<Blame | null>(null)
  let error = $state<string | null>(null)
  let loading = $state(false)
  /** hash of the commit picked in the gutter: its lines are highlighted and its details shown */
  let selHash = $state<string | null>(null)
  let detail = $state<CommitDetail | null>(null)

  let scroller = $state<HTMLDivElement>()
  let scrollTop = $state(0)
  let viewH = $state(600)

  // ───── loading ─────
  let req = 0
  let shown = ''
  /** the blame running: a reload of the same file waits for it and runs once after (`again`) */
  let running: string | null = null
  let again: (() => void) | null = null
  $effect(() => {
    const t = app.annotate
    const r = repo()
    if (!t || !r) return
    t.path
    t.rev
    // a ref (HEAD, a branch) may now point elsewhere; the working tree changes when files do, but
    // not when the watcher saw only other files change
    const refs = app.refsToken
    if (t.rev === null) app.treeToken
    const target = `${r}\0${t.path}\0${t.rev}`
    untrack(() => {
      if (target === lastTarget && refs === lastRefs && !maybeChanged(app.statusFiles, t.path)) return
      lastTarget = target
      lastRefs = refs
      load(r, t)
    })
  })
  let lastTarget = ''
  let lastRefs = -1

  async function load(r: string, t: AnnotateTarget) {
    const key = `${r}\0${t.path}\0${t.rev}`
    // every change in the repository bumps treeToken: slow blames (big files, long history) would
    // pile up while an editor or agent saves other files
    if (running === key) {
      again = () => load(r, t)
      return
    }
    running = key
    again = null
    const fresh = key !== shown
    const id = ++req
    if (fresh) {
      shown = key
      data = null
      error = null
      selHash = null
      detail = null
      loading = true
    }
    try {
      const b = await api.blame(r, t.path, t.rev)
      if (id !== req) return
      data = b
      error = null
      if (selHash && !b.commits.some((c) => c.hash === selHash)) selHash = null
      if (fresh) {
        await tick()
        if (scroller) scroller.scrollTop = t.line ? Math.max(0, (t.line - 1) * ROW - viewH / 3) : 0
        scrollTop = scroller?.scrollTop ?? 0
      }
    } catch (e) {
      if (id === req) {
        error = String(e)
        if (fresh) data = null
      }
    } finally {
      if (id === req) loading = false
      if (running === key) running = null
      const next = again as (() => void) | null // set by a call made meanwhile
      again = null
      next?.()
    }
  }

  // ───── per-commit labels and age shading (computed once per commit, not per line) ─────
  const dateFmt = (t: number) => new Date(t * 1000).toLocaleDateString([], { year: 'numeric', month: '2-digit', day: '2-digit' })
  const labels = $derived(
    (data?.commits ?? []).map((c) =>
      c.uncommitted
        ? { date: '', author: 'Not committed yet', hash: '', tip: 'Not committed yet (working tree)' }
        : {
            date: dateFmt(c.time),
            author: c.author,
            hash: short(c.hash),
            tip: `${c.hash}\n${c.author} <${c.email}>\n${fmtDate(c.time)}${c.path !== app.annotate?.path ? `\nas ${c.path}` : ''}\n\n${c.summary}\n\nClick for details · double-click to show in Log`,
          },
    ),
  )
  // newer commits get a stronger tint, like JetBrains' annotation colours
  const shade = $derived.by(() => {
    const cs = data?.commits ?? []
    const times = [...new Set(cs.filter((c) => !c.uncommitted).map((c) => c.time))].sort((a, b) => a - b)
    const rank = new Map(times.map((t, i) => [t, i]))
    return cs.map((c) => {
      if (c.uncommitted) return 'var(--add-bg)'
      const k = times.length > 1 ? rank.get(c.time)! / (times.length - 1) : 1
      return `rgba(53, 116, 240, ${(0.03 + 0.27 * k).toFixed(3)})`
    })
  })
  const selIdx = $derived(selHash && data ? data.commits.findIndex((c) => c.hash === selHash) : -1)
  const selCommit = $derived(selIdx >= 0 ? data!.commits[selIdx] : null)

  // width of the longest line (tabs count 4), so the text can scroll sideways
  const maxCols = $derived.by(() => {
    let m = 0
    for (const l of data?.lines ?? []) {
      const n = l.text.length + (l.text.includes('\t') ? (l.text.match(/\t/g)?.length ?? 0) * 3 : 0)
      if (n > m) m = n
    }
    return m
  })
  const numW = $derived(String(data?.lines.length ?? 0).length + 2)

  // ───── virtual list ─────
  const n = $derived(data?.lines.length ?? 0)
  const top = $derived(Math.floor(scrollTop / ROW))
  const start = $derived(Math.max(0, top - 20))
  const end = $derived(Math.min(n, Math.ceil((scrollTop + viewH) / ROW) + 20))

  function onScroll() {
    scrollTop = scroller!.scrollTop
    // remembered for coming back to this tab and for Back after Annotate Previous Revision
    if (app.annotate) app.annotate.line = Math.floor((scrollTop + viewH / 3) / ROW) + 1
  }

  // ───── actions ─────
  let detailReq = 0
  async function pick(ci: number) {
    const c = data?.commits[ci]
    if (!c) return
    selHash = c.hash
    detail = null
    const r = repo()
    if (!r || c.uncommitted) return
    const id = ++detailReq
    try {
      const d = await api.commitDetail(r, c.hash)
      if (id === detailReq) detail = d
    } catch {
      /* the gutter data is still shown */
    }
  }

  function reveal(c: BlameCommit) {
    if (!c.uncommitted) showInLog(c.hash)
  }

  function lineMenu(ci: number, orig: number, e: MouseEvent) {
    const c = data?.commits[ci]
    if (!c) return
    pick(ci)
    const items: (MenuItem | '-')[] = [
      { label: 'Show in Log', disabled: c.uncommitted, action: () => reveal(c) },
      { label: 'Annotate Previous Revision', disabled: !c.previous, action: () => annotatePrevious(c, orig) },
      '-',
      { label: 'Copy Revision Number', disabled: c.uncommitted, action: () => copyText(c.hash) },
      { label: 'Copy Subject', disabled: c.uncommitted, action: () => copyText(c.summary) },
    ]
    showMenu(e, items)
  }

  const t = $derived(app.annotate)
  const name = $derived(t ? splitPath(t.path).name : '')
</script>

<div class="annotate">
  <div class="bar row">
    {#if app.annotateBack.length}
      <button class="flat" onclick={annotateBack} title="Back to the newer revision">◀ Back</button>
    {/if}
    <span class="ellipsis grow" title={t?.path}>
      <b>{name}</b>
      <span class="dim">{t && t.path !== name ? t.path : ''}</span>
      <span class="muted">· {t?.rev ? `at ${/^[0-9a-f]{40}$/.test(t.rev) ? short(t.rev) : t.rev}` : 'working tree'}</span>
    </span>
    {#if data && !data.note}
      <span class="dim small">
        {data.totalLines.toLocaleString()} lines · {data.commits.filter((c) => !c.uncommitted).length} commits
        {#if data.truncated}· first {data.lines.length.toLocaleString()} annotated{/if}
      </span>
    {/if}
    {#if loading}<span class="dim small">Annotating…</span>{/if}
    {#if t && !t.rev}
      <button class="flat" onclick={() => openInEditor([t.path])} title="Open in Editor">Open in Editor</button>
    {/if}
    <button class="flat" onclick={() => closeTab('annotate')} title="Close">✕</button>
  </div>

  {#if error}
    <div class="empty">{error}</div>
  {:else if data?.note}
    <div class="empty">{data.note}</div>
  {:else if data && !data.lines.length}
    <div class="empty">Empty file</div>
  {:else if !data}
    <div class="empty">{loading ? 'Annotating…' : ''}</div>
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="scroller mono" bind:this={scroller} bind:clientHeight={viewH} onscroll={onScroll} tabindex="0">
      <div class="canvas" style="height:{n * ROW}px;min-width:calc(var(--gut) + {numW}ch + {maxCols}ch + 24px)">
        {#each data.lines.slice(start, end) as l, i (start + i)}
          {@const idx = start + i}
          {@const lab = labels[l.commit]}
          {@const head = l.first || idx === top}
          <div class="aline" class:hl={l.commit === selIdx} class:runstart={l.first && idx > 0} style="top:{idx * ROW}px">
            <div class="side">
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <div
                class="gut"
                style="background:{shade[l.commit]}"
                title={lab.tip}
                onclick={() => pick(l.commit)}
                ondblclick={() => reveal(data!.commits[l.commit])}
                oncontextmenu={(e) => lineMenu(l.commit, l.orig, e)}
              >
                {#if head}
                  <span class="g-date">{lab.date}</span>
                  <span class="g-author ellipsis" class:dim={!lab.date}>{lab.author}</span>
                  <span class="g-hash dim">{lab.hash}</span>
                {/if}
              </div>
              <span class="ln" style="width:{numW}ch">{idx + 1}</span>
            </div>
            <span class="code">{l.text}</span>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  {#if selCommit}
    <div class="details row">
      <div class="grow meta selectable">
        {#if selCommit.uncommitted}
          <div><b>Not committed yet</b> <span class="dim">— changes in the working tree</span></div>
        {:else}
          <div class="msg">{detail?.message.trim() ?? selCommit.summary}</div>
          <div class="dim small">
            <span class="mono">{short(selCommit.hash)}</span> · {selCommit.author} &lt;{selCommit.email}&gt; · {fmtDate(selCommit.time)}
            {#if selCommit.path !== t?.path}· as {selCommit.path}{/if}
          </div>
        {/if}
      </div>
      <div class="actions">
        {#if !selCommit.uncommitted}
          <button class="primary" onclick={() => reveal(selCommit!)}>Show in Log</button>
        {/if}
        <button disabled={!selCommit.previous} onclick={() => annotatePrevious(selCommit!, data?.lines.find((l) => l.commit === selIdx)?.orig)} title={selCommit.previous ? `Annotate ${selCommit.previousPath ?? ''} at ${short(selCommit.previous)}` : 'No earlier revision'}>Annotate Previous Revision</button>
        {#if !selCommit.uncommitted}
          <button class="flat" onclick={() => copyText(selCommit!.hash)}>Copy Hash</button>
        {/if}
        <button class="flat" onclick={() => (selHash = null)} title="Hide details">✕</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .annotate {
    --gut: 290px;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg2);
  }
  .bar {
    gap: 8px;
    padding: 4px 8px;
    min-height: 34px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  .small {
    font-size: 11.5px;
  }
  .scroller {
    flex: 1;
    min-height: 0;
    overflow: auto;
    outline: none;
    position: relative;
    font-size: 12px;
    line-height: 18px;
  }
  .canvas {
    position: relative;
  }
  .aline {
    position: absolute;
    left: 0;
    right: 0;
    height: 18px;
    display: flex;
    white-space: pre;
  }
  .side {
    position: sticky;
    left: 0;
    z-index: 1;
    display: flex;
    flex: none;
    background: var(--panel);
  }
  .gut {
    width: var(--gut);
    display: flex;
    gap: 8px;
    padding: 0 8px;
    font-family: var(--ui);
    font-size: 11.5px;
    color: var(--fg2);
    cursor: pointer;
    border-right: 1px solid var(--border);
  }
  .runstart .gut {
    box-shadow: inset 0 1px 0 var(--border);
  }
  .gut:hover {
    color: var(--fg);
    outline: 1px solid var(--border2);
    outline-offset: -1px;
  }
  .hl .gut {
    color: var(--fg);
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .hl .code {
    background: var(--mod-bg);
  }
  .g-date {
    flex: none;
    width: 74px;
    font-variant-numeric: tabular-nums;
  }
  .g-author {
    flex: 1;
    min-width: 0;
  }
  .g-hash {
    flex: none;
    font-family: var(--mono);
    font-size: 11px;
  }
  .ln {
    flex: none;
    text-align: right;
    padding-right: 8px;
    color: var(--fg3);
    background: var(--panel);
  }
  .code {
    flex: 1;
    padding-left: 8px;
    padding-right: 12px;
    tab-size: 4;
    user-select: text;
    -webkit-user-select: text;
  }
  .details {
    flex: none;
    gap: 10px;
    align-items: flex-start;
    padding: 8px 12px;
    border-top: 1px solid var(--border2);
    background: var(--panel);
    max-height: 35%;
    overflow-y: auto;
  }
  .msg {
    white-space: pre-wrap;
    word-break: break-word;
    margin-bottom: 4px;
  }
  .actions {
    display: flex;
    gap: 6px;
    flex: none;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
</style>
