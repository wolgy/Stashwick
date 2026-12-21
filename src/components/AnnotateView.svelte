<script lang="ts">
  import Icon from './Icon.svelte'
  import LineHistory from './LineHistory.svelte'
  import { tick, untrack } from 'svelte'
  import { api, type Blame, type BlameCommit, type CommitDetail } from '../lib/api'
  import { app, repo, showMenu, openInEditor, closeTab, type AnnotateTarget, type MenuItem } from '../lib/store.svelte'
  import { annotatePrevious, annotateBack, showInLog } from '../lib/actions'
  import { copyText, short, fmtDate, maybeChanged } from '../lib/ui'
  import { splitPath } from '../lib/paths'
  import { blameDate, blameShades } from '../lib/blame'
  import { singleFlight } from '../lib/singleFlight'
  import { counted, t } from '../lib/i18n'
  import { newest } from '../lib/newest'

  const ROW = 18
  /** lines drawn above and below the view, so a quick scroll doesn't show blank rows before they render */
  const OVERSCAN_ROWS = 20

  // raw: thousands of lines, only ever replaced
  let data = $state.raw<Blame | null>(null)
  let error = $state<string | null>(null)
  let loading = $state(false)
  /** hash of the commit picked in the gutter: its lines are highlighted and its details shown */
  let selHash = $state<string | null>(null)
  let detail = $state<CommitDetail | null>(null)

  /** lines picked by their numbers (1-based, a ≤ b), for Show History for Lines */
  let picked = $state<{ a: number; b: number } | null>(null)
  let pickAnchor = 0
  /** the line history shown over the tab */
  let history = $state<{ repo: string; path: string; rev: string | null; start: number; end: number } | null>(null)

  function pickLine(line: number, extend: boolean) {
    if (extend && picked) {
      picked = { a: Math.min(pickAnchor, line), b: Math.max(pickAnchor, line) }
      return
    }
    pickAnchor = line
    picked = picked && picked.a === line && picked.b === line ? null : { a: line, b: line }
  }
  const inPicked = (line: number) => !!picked && line >= picked.a && line <= picked.b
  /** the picked lines, or `line` alone when it is outside them */
  const rangeFor = (line?: number) => (line === undefined || inPicked(line) ? picked : { a: line, b: line })
  const historyLabel = (r: { a: number; b: number }) =>
    r.a === r.b ? t('annotate.showLineHistory', { line: r.a }) : t('annotate.showLinesHistory', { start: r.a, end: r.b })
  /** the history of the picked lines, or of `line` when it is outside them */
  function showLineHistory(line?: number) {
    const r = repo()
    const at = app.annotate
    const range = rangeFor(line)
    if (!r || !at || !range) return
    history = { repo: r, path: at.path, rev: at.rev, start: range.a, end: range.b }
  }

  let scroller = $state<HTMLDivElement>()
  let scrollTop = $state(0)
  let viewH = $state(600)

  // ───── loading ─────
  const blameLoad = newest()
  let shown = ''
  /** the file and refs last loaded: a change elsewhere in the repository doesn't load it again */
  let lastTarget = ''
  let lastRefs = -1
  const targetKey = (r: string, at: AnnotateTarget) => `${r}\0${at.path}\0${at.rev}`
  // every change in the repository bumps treeToken: slow blames (big files, long history) would pile
  // up while an editor or agent saves other files, so a reload of the file being blamed waits for
  // that run and runs once after it, for the target as it is then
  const blameOnce = singleFlight(async (key: string) => {
    const r = repo()
    const at = app.annotate
    // another file came meanwhile: its own run loads it
    if (r && at && targetKey(r, at) === key) await load(r, at)
  })

  $effect(() => {
    const at = app.annotate
    const r = repo()
    if (!at || !r) return
    at.path
    at.rev
    // a ref (HEAD, a branch) may now point elsewhere; the working tree changes when files do, but
    // not when the watcher saw only other files change
    const refs = app.refsToken
    if (at.rev === null) app.treeToken
    const key = targetKey(r, at)
    untrack(() => {
      if (key === lastTarget && refs === lastRefs && !maybeChanged(app.statusFiles, at.path)) return
      lastTarget = key
      lastRefs = refs
      blameOnce(key)
    })
  })

  async function load(r: string, tg: AnnotateTarget) {
    const key = targetKey(r, tg)
    const fresh = key !== shown
    const isNewest = blameLoad.begin()
    if (fresh) {
      shown = key
      data = null
      error = null
      selHash = null
      detail = null
      picked = null
      loading = true
    }
    try {
      const b = await api.blame(r, tg.path, tg.rev, 'annotate')
      if (!isNewest()) return
      data = b
      error = null
      if (selHash && !b.commits.some((c) => c.hash === selHash)) selHash = null
      if (fresh) {
        await tick()
        if (scroller) scroller.scrollTop = tg.line ? Math.max(0, (tg.line - 1) * ROW - viewH / 3) : 0
        scrollTop = scroller?.scrollTop ?? 0
      }
    } catch (e) {
      if (isNewest()) {
        error = String(e)
        if (fresh) data = null
      }
    } finally {
      if (isNewest()) loading = false
    }
  }

  // ───── per-commit labels and age shading (computed once per commit, not per line) ─────
  const labels = $derived(
    (data?.commits ?? []).map((c) =>
      c.uncommitted
        ? { date: '', author: t('annotate.notCommittedYet'), hash: '', tip: t('annotate.notCommittedYetTip') }
        : {
            date: blameDate(c.time),
            author: c.author,
            hash: short(c.hash),
            tip: `${c.hash}\n${c.author} <${c.email}>\n${fmtDate(c.time)}${c.path !== app.annotate?.path ? `\n${t('annotate.asPath', { path: c.path })}` : ''}\n\n${c.summary}\n\n${t('annotate.clickForDetails')}`,
          },
    ),
  )
  const shade = $derived(blameShades(data?.commits ?? []))
  /** how many commits the annotated lines come from (uncommitted lines are not one) */
  const committed = $derived(data ? data.commits.filter((c) => !c.uncommitted).length : 0)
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
  const start = $derived(Math.max(0, top - OVERSCAN_ROWS))
  const end = $derived(Math.min(n, Math.ceil((scrollTop + viewH) / ROW) + OVERSCAN_ROWS))

  function onScroll() {
    scrollTop = scroller!.scrollTop
    // remembered for coming back to this tab and for Back after Annotate Previous Revision
    if (app.annotate) app.annotate.line = Math.floor((scrollTop + viewH / 3) / ROW) + 1
  }

  // ───── actions ─────
  const detailLoad = newest()
  async function pick(ci: number) {
    const c = data?.commits[ci]
    if (!c) return
    selHash = c.hash
    detail = null
    // an earlier pick's details still loading must not land on this one
    detailLoad.cancel()
    const r = repo()
    if (!r || c.uncommitted) return
    await detailLoad.run(
      api.commitDetail(r, c.hash),
      (d) => (detail = d),
      () => {
        /* the gutter data is still shown */
      },
    )
  }

  function reveal(c: BlameCommit) {
    if (!c.uncommitted) showInLog(c.hash)
  }

  function lineMenu(ci: number, orig: number, line: number, e: MouseEvent) {
    const c = data?.commits[ci]
    if (!c) return
    pick(ci)
    const items: (MenuItem | '-')[] = [
      { label: historyLabel(rangeFor(line)!), action: () => showLineHistory(line) },
      '-',
      { label: t('annotate.showInLog'), disabled: c.uncommitted, action: () => reveal(c) },
      { label: t('annotate.annotatePrevious'), disabled: !c.previous, action: () => annotatePrevious(c, orig) },
      '-',
      { label: t('annotate.copyRevision'), disabled: c.uncommitted, action: () => copyText(c.hash) },
      { label: t('annotate.copySubject'), disabled: c.uncommitted, action: () => copyText(c.summary) },
    ]
    showMenu(e, items)
  }

  const target = $derived(app.annotate)
  const name = $derived(target ? splitPath(target.path).name : '')
</script>

<div class="annotate">
  <div class="bar row">
    {#if app.annotateBack.length}
      <button class="flat" onclick={annotateBack} title={t('annotate.backTip')}>◀ {t('annotate.back')}</button>
    {/if}
    <span class="ellipsis grow" title={target?.path}>
      <b>{name}</b>
      <span class="dim">{target && target.path !== name ? target.path : ''}</span>
      <span class="muted">
        · {target?.rev
          ? t('annotate.atRev', { rev: /^[0-9a-f]{40}$/.test(target.rev) ? short(target.rev) : target.rev })
          : t('annotate.workingTree')}
      </span>
    </span>
    {#if data && !data.note}
      <span class="dim small">
        {t('annotate.lineCount', counted(data.totalLines))} · {t('annotate.commitCount', counted(committed))}
        {#if data.truncated}· {t('annotate.firstAnnotated', counted(data.lines.length))}{/if}
      </span>
    {/if}
    {#if loading}<span class="dim small">{t('annotate.annotating')}</span>{/if}
    {#if picked}
      <button class="flat" onclick={() => showLineHistory()} title={t('annotate.lineHistoryTip')}>
        {historyLabel(picked)}
      </button>
    {/if}
    {#if target && !target.rev}
      <button class="flat" onclick={() => openInEditor([target.path])} title={t('annotate.openInEditor')}>
        {t('annotate.openInEditor')}
      </button>
    {/if}
    <button class="flat" onclick={() => closeTab('annotate')} title={t('common.close')}><Icon name="close" /></button>
  </div>

  {#if error}
    <div class="empty">{error}</div>
  {:else if data?.note}
    <div class="empty">{data.note}</div>
  {:else if data && !data.lines.length}
    <div class="empty">{t('annotate.emptyFile')}</div>
  {:else if !data}
    <div class="empty">{loading ? t('annotate.annotating') : ''}</div>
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
                oncontextmenu={(e) => lineMenu(l.commit, l.orig, idx + 1, e)}
              >
                {#if head}
                  <span class="g-date">{lab.date}</span>
                  <span class="g-author ellipsis" class:dim={!lab.date}>{lab.author}</span>
                  <span class="g-hash dim">{lab.hash}</span>
                {/if}
              </div>
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span
                class="ln"
                class:picked={inPicked(idx + 1)}
                style="width:{numW}ch"
                title={t('annotate.pickLinesTip')}
                onclick={(e) => pickLine(idx + 1, e.shiftKey)}
                oncontextmenu={(e) => lineMenu(l.commit, l.orig, idx + 1, e)}
              >
                {idx + 1}
              </span>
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
          <div><b>{t('annotate.notCommittedYet')}</b> <span class="dim">{t('annotate.workingTreeChanges')}</span></div>
        {:else}
          <div class="msg">{detail?.message.trim() ?? selCommit.summary}</div>
          <div class="dim small">
            <span class="mono">{short(selCommit.hash)}</span> · {selCommit.author} &lt;{selCommit.email}&gt; · {fmtDate(selCommit.time)}
            {#if selCommit.path !== target?.path}· {t('annotate.asPath', { path: selCommit.path })}{/if}
          </div>
        {/if}
      </div>
      <div class="actions">
        {#if !selCommit.uncommitted}
          <button class="primary" onclick={() => reveal(selCommit!)}>{t('annotate.showInLog')}</button>
        {/if}
        <button
          disabled={!selCommit.previous}
          onclick={() => annotatePrevious(selCommit!, data?.lines.find((l) => l.commit === selIdx)?.orig)}
          title={selCommit.previous
            ? t('annotate.annotatePreviousTip', { path: selCommit.previousPath ?? '', rev: short(selCommit.previous) })
            : t('annotate.noEarlierRevision')}
        >
          {t('annotate.annotatePrevious')}
        </button>
        {#if !selCommit.uncommitted}
          <button class="flat" onclick={() => copyText(selCommit!.hash)}>{t('annotate.copyHash')}</button>
        {/if}
        <button class="flat" onclick={() => (selHash = null)} title={t('annotate.hideDetails')}><Icon name="close" /></button>
      </div>
    </div>
  {/if}
  {#if history}
    <LineHistory {...history} onClose={() => (history = null)} />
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
    cursor: pointer;
    user-select: none;
  }
  .ln:hover {
    color: var(--fg);
  }
  .ln.picked {
    color: var(--accent-fg);
    background: var(--accent);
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
