<script lang="ts">
  import Icon from './Icon.svelte'
  import { untrack } from 'svelte'
  import { api, type BulkResult, type RepoDetails, type RepoSummary } from '../lib/api'
  import {
    app,
    workspace,
    setActiveRepo,
    showMenu,
    openInEditor,
    openCompare,
    closeTab,
    visibleWorktrees,
    refreshSummaries,
  } from '../lib/store.svelte'
  import { fetchWorkspace, pullWorkspace, fetchOne, pullOne } from '../lib/syncActions'
  import { reviewWorktree, finishWorktree, canFinish } from '../lib/worktreeActions'
  import { worktreeMenuItems } from '../lib/menus'
  import { summaryBranch, fmtDate, stateLabel } from '../lib/ui'
  import { samePath, repoName } from '../lib/paths'
  import { t } from '../lib/i18n'
  import { singleFlight } from '../lib/singleFlight'
  import { reposIn, sectionById } from '../lib/sections'
  import { attentionOf, NEEDS_ATTENTION, type AttentionLevel } from '../lib/attention'

  // The Overview tab: every repository of the workspace and each linked worktree the sidebar shows.
  // Built from the sidebar summaries; last commit time and base branch come from api.repoDetails,
  // loaded only for rows whose branch or HEAD activity changed since the last load.

  interface Row {
    path: string
    /** the workspace entry it belongs to (itself for a main checkout) */
    main: string
    linked: boolean
    /** position in the sidebar (tie-breaker) */
    order: number
    s: RepoSummary | undefined
    /** branch name; null when detached or not loaded yet */
    branch: string | null
    d: RepoDetails | undefined
    /** last Fetch All / Pull All result when it was skipped or failed */
    note: BulkResult | undefined
    /** see attentionOf */
    level: AttentionLevel
    reasons: string[]
  }

  const ws = $derived(workspace())
  /** opened from a section's header: only its repositories (see sections.ts) */
  const section = $derived(sectionById(ws, app.overviewSection))
  const shownRepos = $derived(section ? reposIn(ws, section.id) : ws.repos)
  let details = $state.raw<Record<string, { key: string; d: RepoDetails }>>({})

  function makeRow(path: string, main: string, linked: boolean, order: number, wtBranch: string | null): Row {
    const s = app.summaries[path]
    const note = app.bulkNotes[path]
    const { level, reasons } = attentionOf(s, note)
    const branch = s ? summaryBranch(s.branch) : wtBranch
    return {
      path,
      main,
      linked,
      order,
      s,
      branch,
      note,
      d: details[path]?.d,
      level,
      reasons,
    }
  }

  const rows = $derived.by(() => {
    const out: Row[] = []
    for (const r of shownRepos) {
      out.push(makeRow(r, r, false, out.length, null))
      for (const w of visibleWorktrees(r)) out.push(makeRow(w.path, r, true, out.length, w.branch))
    }
    return out
  })

  // ───── sorting ─────
  type Col = 'attention' | 'name' | 'branch' | 'changes' | 'commit'
  /** the direction a column sorts in when first clicked */
  const firstDesc: Record<Col, boolean> = { attention: true, name: false, branch: false, changes: true, commit: true }
  let sortBy = $state<Col>('attention')
  let desc = $state(true)
  function sortOn(c: Col) {
    if (sortBy === c) desc = !desc
    else {
      sortBy = c
      desc = firstDesc[c]
    }
  }
  const key = (r: Row, c: Col): number | string => {
    switch (c) {
      case 'attention':
        return r.level * 100 + r.reasons.length
      case 'name':
        return repoName(r.path).toLowerCase()
      case 'branch':
        return (r.branch ?? '￿').toLowerCase()
      case 'changes':
        return r.s?.changes ?? 0
      case 'commit':
        return r.d?.lastCommit ?? 0
    }
  }
  const sorted = $derived(
    [...rows].sort((a, b) => {
      const ka = key(a, sortBy)
      const kb = key(b, sortBy)
      const c = ka < kb ? -1 : ka > kb ? 1 : 0
      return (desc ? -c : c) || a.order - b.order
    }),
  )
  const arrow = (c: Col) => (sortBy === c ? (desc ? ' ▾' : ' ▴') : '')

  // ───── details (last commit, base branch) ─────
  let loading = $state(false)
  let force = false
  const detailKey = (r: Row) => `${r.s?.branch ?? ''}\0${r.s?.lastActivity ?? 0}`
  $effect(() => {
    // re-read when a row's branch or HEAD activity changes (commit, checkout, pull…)
    rows.forEach(detailKey)
    untrack(() => loadDetails())
  })

  /** the rows whose details are out of date; all of them after `force` is set (Reload) */
  const loadDetails = singleFlight(async () => {
    const all = force
    force = false
    const want = rows.filter((r) => r.s && !r.s.error && (all || details[r.path]?.key !== detailKey(r)))
    if (!want.length) return
    const keys = new Map(want.map((r) => [r.path, detailKey(r)]))
    loading = true
    try {
      const res = await api.repoDetails([...keys.keys()])
      const next = { ...details }
      for (const d of res) next[d.path] = { key: keys.get(d.path) ?? '', d }
      details = next
    } catch (e) {
      console.error('repo details:', e)
    } finally {
      loading = false
    }
  })

  async function reload() {
    await refreshSummaries()
    force = true
    await loadDetails()
  }

  // ───── row actions ─────
  function openRow(r: Row) {
    setActiveRepo(r.path)
    app.view = 'commit'
  }
  /** what the branch is compared with: the base branch, unless that is the branch itself */
  const compareBase = (r: Row) => (r.d?.base && r.d.base !== r.branch && !r.s?.error ? r.d.base : null)
  const finishable = (r: Row) => canFinish(r.linked, r.branch, r.d?.base ? { name: r.d.base } : null)
  function compareRow(r: Row) {
    const base = compareBase(r)
    if (base) openCompare(r.path, base, r.branch ?? 'HEAD', 'merge-base')
  }
  const pending = (r: Row) => !!app.bulk?.pending.includes(r.path)

  function rowMenu(e: MouseEvent, r: Row) {
    const base = compareBase(r)
    showMenu(
      e,
      worktreeMenuItems(r.path, {
        open: { label: t('common.open'), action: () => openRow(r) },
        branch: r.branch,
        noReview: !!r.s?.error,
        main: !r.linked,
        noFinish: !finishable(r) || !!r.s?.error,
        extra: [
          { label: t('overview.fetch'), disabled: !!app.bulk, action: () => fetchOne(r.path) },
          { label: t('overview.pullFastForward'), disabled: !!app.bulk, action: () => pullOne(r.path) },
          '-',
          {
            label: base ? t('overview.compareWith', { base }) : t('overview.compareWithBase'),
            disabled: !base,
            action: () => compareRow(r),
          },
        ],
      }),
    )
  }

  const counts = $derived({
    repos: rows.filter((r) => !r.linked).length,
    worktrees: rows.filter((r) => r.linked).length,
    attention: rows.filter((r) => r.level >= NEEDS_ATTENTION).length,
  })
</script>

<div class="overview">
  <div class="bar row">
    <b class="ellipsis">
      {ws.name}{#if section}{` › ${section.name}`}{/if}
    </b>
    <span class="dim small">
      {t('overview.repositories', { count: counts.repos })}{#if counts.worktrees}
        · {t('overview.worktrees', { count: counts.worktrees })}{/if}
      {#if counts.attention}
        · <span class="warn">{t('overview.needAttention', { count: counts.attention })}</span>{/if}
    </span>
    <span class="grow"></span>
    {#if app.bulk}<span class="dim small">{app.bulk.title}… {app.bulk.done}/{app.bulk.total}</span>{:else if loading}<span
        class="dim small"
      >
        {t('common.loading')}
      </span>{/if}
    <!-- the whole workspace, also in a section's Overview (the section's header menu fetches or pulls just that section) -->
    <button class="flat" disabled={!!app.bulk || !ws.repos.length} onclick={() => fetchWorkspace()} title={t('overview.fetchAllTitle')}>
      <Icon name="fetch" inline />
      {t('overview.fetchAll')}
    </button>
    <button class="flat" disabled={!!app.bulk || !ws.repos.length} onclick={() => pullWorkspace()} title={t('overview.pullAllTitle')}>
      <Icon name="pull" inline />
      {t('overview.pullAll')}
    </button>
    <button class="flat" onclick={reload} title={t('common.refresh')}><Icon name="refresh" inline /></button>
    <button class="flat" onclick={() => closeTab('overview')} title={t('common.close')}><Icon name="close" inline /></button>
  </div>

  <div class="scroll">
    <table>
      <thead>
        <tr>
          <th class="mark" title={t('overview.needsAttentionFirst')}>
            <button class="flat" onclick={() => sortOn('attention')}><Icon name="flag" inline />{arrow('attention')}</button>
          </th>
          <th><button class="flat" onclick={() => sortOn('name')}>{t('overview.colName')}{arrow('name')}</button></th>
          <th><button class="flat" onclick={() => sortOn('branch')}>{t('overview.colBranch')}{arrow('branch')}</button></th>
          <th class="num"><button class="flat" onclick={() => sortOn('changes')}>{t('overview.colChanges')}{arrow('changes')}</button></th>
          <th class="num" title={t('overview.aheadBehindTitle')}>↑ ↓</th>
          <th>{t('overview.colState')}</th>
          <th><button class="flat" onclick={() => sortOn('commit')}>{t('overview.colLastCommit')}{arrow('commit')}</button></th>
          <th>{t('overview.colLastFetch')}</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each sorted as r (r.path)}
          {@const s = r.s}
          {@const base = compareBase(r)}
          <tr
            class:active={!!app.config.activeRepo && samePath(app.config.activeRepo, r.path)}
            ondblclick={() => openRow(r)}
            oncontextmenu={(e) => rowMenu(e, r)}
            title={r.path}
          >
            <td class="mark">
              {#if pending(r)}
                <span class="spin" title="{app.bulk?.title}…"><Icon name="spinner" inline /></span>
              {:else if r.level}
                <span class="dot l{r.level}" title={r.reasons.join('\n')}>●</span>
              {/if}
            </td>
            <td class="name">
              <div class="row">
                {#if r.linked}<span class="wt" title={t('overview.linkedWorktreeOf', { repo: repoName(r.main) })}>
                    <Icon name="worktree" inline />
                  </span>{/if}
                <span class="ellipsis" class:main={!r.linked}>{repoName(r.path)}</span>
                {#if r.linked}<span class="dim small ellipsis">{repoName(r.main)}</span>{/if}
              </div>
            </td>
            <td class="branch">
              {#if s?.error}
                <span class="err ellipsis"><Icon name="warning" inline /> {s.error}</span>
              {:else}
                <span class="mono"><Icon name="branch" inline /> {s?.branch ?? r.branch ?? '…'}</span>
                {#if s?.upstream}<span class="dim small"> → {s.upstream}</span>
                {:else if s && r.branch}<span class="dim small"> {t('overview.noUpstream')}</span>{/if}
              {/if}
            </td>
            <td class="num">
              {#if s?.conflicts}<span class="badge conflict" title={t('overview.conflicts')}>!{s.conflicts}</span>{/if}
              {#if s && s.changes > s.conflicts}<span class="badge" title={t('overview.changedFiles')}>
                  {s.changes - s.conflicts}{s.changesCapped ? '+' : ''}
                </span>{/if}
            </td>
            <td class="num ab">
              {#if s?.ahead}<span title={t('overview.aheadToPush')}>↑{s.ahead}</span>{/if}
              {#if s?.behind}<span title={t('overview.behindToPull')}>↓{s.behind}</span>{/if}
            </td>
            <td>
              {#if s?.state}<span class="state">{stateLabel(s.state)}</span>{/if}
            </td>
            <td class="muted small nowrap">{r.d?.lastCommit ? fmtDate(r.d.lastCommit) : ''}</td>
            <td class="note small">
              {#if r.note}
                <span class="ellipsis" class:err={r.note.outcome === 'error'} class:dim={r.note.outcome !== 'error'} title={r.note.message}>
                  {t(r.note.outcome === 'error' ? 'overview.noteFailed' : 'overview.noteSkipped', {
                    message: r.note.message.split('\n')[0],
                  })}
                </span>
              {/if}
            </td>
            <td class="acts">
              <button class="flat" onclick={() => openRow(r)} title={t('overview.openTitle')}>{t('common.open')}</button>
              <button class="flat" disabled={!!app.bulk} onclick={() => fetchOne(r.path)} title={t('overview.fetchTitle')}>
                {t('overview.fetch')}
              </button>
              <button class="flat" disabled={!!app.bulk} onclick={() => pullOne(r.path)} title={t('overview.pullTitle')}>
                {t('overview.pull')}
              </button>
              <button
                class="flat"
                disabled={!base}
                onclick={() => compareRow(r)}
                title={base ? t('overview.compareTitle', { branch: r.branch ?? 'HEAD', base }) : t('overview.noBaseTitle')}
              >
                {t('overview.compare')}
              </button>
              <button
                class="flat"
                disabled={!!s?.error}
                onclick={() => reviewWorktree(r.path)}
                title={r.d?.base ? t('overview.reviewTitle', { base: r.d.base }) : t('overview.reviewTitleNoBase')}
              >
                {t('overview.review')}
              </button>
              <button class="flat" onclick={() => openInEditor([r.path])} title={t('overview.openInEditor')}>{t('overview.editor')}</button>
              {#if finishable(r)}<button
                  class="flat"
                  disabled={!!s?.error}
                  onclick={() => finishWorktree(r.path)}
                  title={t(r.linked ? 'overview.finishTitle' : 'app.finishBranchTitle')}
                >
                  {t('overview.finish')}
                </button>{/if}
            </td>
          </tr>
        {:else}
          <tr><td colspan="9" class="dim empty-row">{t('overview.noRepos')}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .overview {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg2);
  }
  .bar {
    gap: 6px;
    padding: 4px 8px 4px 12px;
    min-height: 36px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  .small {
    font-size: 11.5px;
  }
  .warn {
    color: var(--warn);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12.5px;
  }
  thead th {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
    text-align: left;
    font-weight: 500;
    color: var(--fg2);
    padding: 2px 6px;
    white-space: nowrap;
  }
  th button {
    padding: 1px 4px;
    margin-left: -4px;
    color: inherit;
    font-weight: inherit;
  }
  td {
    padding: 3px 6px;
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
    vertical-align: middle;
  }
  tbody tr:hover {
    background: var(--hover);
  }
  tbody tr.active {
    background: var(--sel);
  }
  .num {
    text-align: right;
  }
  th.num button {
    margin-left: 0;
  }
  .mark {
    width: 22px;
    text-align: center;
  }
  .dot {
    font-size: 10px;
  }
  .dot.l4 {
    color: var(--danger);
  }
  .dot.l3 {
    color: var(--warn);
  }
  .dot.l2 {
    color: var(--accent-text);
  }
  .dot.l1 {
    color: var(--fg3);
  }
  .name {
    max-width: 260px;
  }
  .name .row {
    gap: 5px;
  }
  .name .main {
    font-weight: 500;
  }
  .wt {
    color: var(--accent-text);
  }
  .branch {
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ab {
    color: var(--accent-text);
    font-size: 11.5px;
  }
  .ab span + span {
    margin-left: 4px;
  }
  .nowrap {
    white-space: nowrap;
  }
  .note {
    max-width: 240px;
  }
  .note span {
    display: block;
  }
  .acts {
    width: 1%;
    text-align: right;
  }
  .acts button {
    padding: 1px 6px;
    font-size: 12px;
    color: var(--fg2);
  }
  /* only on the row pointed at, the active one and the one with the keyboard focus (WebKit: Option+Tab); the others keep the space */
  tr:not(:hover, .active, :focus-within) .acts button {
    opacity: 0;
  }
  .acts button:hover:not(:disabled) {
    color: var(--fg);
  }
  .empty-row {
    padding: 14px;
  }
</style>
