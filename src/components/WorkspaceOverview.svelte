<script lang="ts">
  import { untrack } from 'svelte'
  import { api, type BulkResult, type RepoDetails, type RepoSummary } from '../lib/api'
  import {
    app, workspace, repoName, setActiveRepo, showMenu, openInEditor, openCompare, fmtDate, closeOverview, visibleWorktrees, refreshSummaries,
    samePath,
  } from '../lib/store.svelte'
  import { fetchWorkspace, pullWorkspace, fetchOne, pullOne, reviewWorktree, finishWorktree } from '../lib/actions'
  import { copyText } from '../lib/ui'
  import { singleFlight } from '../lib/singleFlight'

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
    /** 0 nothing, 1 uncommitted, 2 behind, 3 diverged / last fetch failed, 4 conflicts / merge in progress / error */
    level: number
    reasons: string[]
  }

  const ws = $derived(workspace())
  let details = $state.raw<Record<string, { key: string; d: RepoDetails }>>({})

  const stateLabel: Record<string, string> = {
    merging: 'merge in progress',
    rebasing: 'rebase in progress',
    'cherry-picking': 'cherry-pick in progress',
    reverting: 'revert in progress',
  }
  const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? '' : 's'}`

  function makeRow(path: string, main: string, linked: boolean, order: number, wtBranch: string | null): Row {
    const s = app.summaries[path]
    const note = app.bulkNotes[path]
    const r: [number, string][] = []
    if (s?.error) r.push([4, s.error])
    if (s?.conflicts) r.push([4, plural(s.conflicts, 'conflicted file')])
    if (s?.state) r.push([4, stateLabel[s.state] ?? s.state])
    if (note?.outcome === 'error') r.push([3, `last fetch / pull failed: ${note.message.split('\n')[0]}`])
    if (s?.ahead && s.behind) r.push([3, `diverged from ${s.upstream ?? 'upstream'} (↑${s.ahead} ↓${s.behind})`])
    else if (s?.behind) r.push([2, `${s.behind} behind ${s.upstream ?? 'upstream'}`])
    const uncommitted = (s?.changes ?? 0) - (s?.conflicts ?? 0)
    if (uncommitted > 0) r.push([1, `${plural(uncommitted, 'uncommitted change')}`])
    const branch = s ? (s.branch && !s.branch.startsWith('(') ? s.branch : null) : wtBranch
    return {
      path, main, linked, order, s, branch, note,
      d: details[path]?.d,
      level: Math.max(0, ...r.map((x) => x[0])),
      reasons: r.map((x) => x[1]),
    }
  }

  const rows = $derived.by(() => {
    const out: Row[] = []
    for (const r of ws.repos) {
      out.push(makeRow(r, r, false, out.length, null))
      for (const w of visibleWorktrees(r, true)) out.push(makeRow(w.path, r, true, out.length, w.branch))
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
  function compareRow(r: Row) {
    const base = compareBase(r)
    if (base) openCompare(r.path, base, r.branch ?? 'HEAD', 'merge-base')
  }
  const pending = (r: Row) => !!app.bulk?.pending.includes(r.path)

  function rowMenu(e: MouseEvent, r: Row) {
    const base = compareBase(r)
    showMenu(e, [
      { label: 'Open', action: () => openRow(r) },
      { label: 'Open in Editor', action: () => openInEditor([r.path]) },
      { label: 'Copy Path', action: () => copyText(r.path) },
      '-',
      { label: 'Fetch', disabled: !!app.bulk, action: () => fetchOne(r.path) },
      { label: 'Pull (Fast-Forward Only)', disabled: !!app.bulk, action: () => pullOne(r.path) },
      '-',
      { label: base ? `Compare with ${base}` : 'Compare with Base', disabled: !base, action: () => compareRow(r) },
      { label: 'Review Changes', disabled: !!r.s?.error, action: () => reviewWorktree(r.path) },
      { label: 'Finish Worktree…', disabled: !r.linked || !!r.s?.error, action: () => finishWorktree(r.path) },
    ])
  }

  const counts = $derived({
    repos: rows.filter((r) => !r.linked).length,
    worktrees: rows.filter((r) => r.linked).length,
    attention: rows.filter((r) => r.level > 1).length,
  })
</script>

<div class="overview">
  <div class="bar row">
    <b class="ellipsis">{ws.name}</b>
    <span class="dim small">
      {counts.repos} {counts.repos === 1 ? 'repository' : 'repositories'}{#if counts.worktrees} · {plural(counts.worktrees, 'worktree')}{/if}
      {#if counts.attention} · <span class="warn">{counts.attention} need{counts.attention === 1 ? 's' : ''} attention</span>{/if}
    </span>
    <span class="grow"></span>
    {#if app.bulk}<span class="dim small">{app.bulk.title}… {app.bulk.done}/{app.bulk.total}</span>{:else if loading}<span class="dim small">Loading…</span>{/if}
    <button class="flat" disabled={!!app.bulk || !ws.repos.length} onclick={fetchWorkspace} title="git fetch --all --prune in every repository">⇣ Fetch All</button>
    <button class="flat" disabled={!!app.bulk || !ws.repos.length} onclick={pullWorkspace} title="Fetch, then fast-forward every repository and worktree where that is safe">⤓ Pull All</button>
    <button class="flat" onclick={reload} title="Refresh">⟳</button>
    <button class="flat" onclick={closeOverview} title="Close">✕</button>
  </div>

  <div class="scroll">
    <table>
      <thead>
        <tr>
          <th class="mark" title="Needs attention first"><button class="flat" onclick={() => sortOn('attention')}>⚑{arrow('attention')}</button></th>
          <th><button class="flat" onclick={() => sortOn('name')}>Name{arrow('name')}</button></th>
          <th><button class="flat" onclick={() => sortOn('branch')}>Branch{arrow('branch')}</button></th>
          <th class="num"><button class="flat" onclick={() => sortOn('changes')}>Changes{arrow('changes')}</button></th>
          <th class="num" title="Ahead / behind the upstream">↑ ↓</th>
          <th>State</th>
          <th><button class="flat" onclick={() => sortOn('commit')}>Last commit{arrow('commit')}</button></th>
          <th>Last fetch / pull</th>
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
                <span class="spin" title="{app.bulk?.title}…">◐</span>
              {:else if r.level}
                <span class="dot l{r.level}" title={r.reasons.join('\n')}>●</span>
              {/if}
            </td>
            <td class="name">
              <div class="row">
                {#if r.linked}<span class="wt" title="Linked worktree of {repoName(r.main)}">⧉</span>{/if}
                <span class="ellipsis" class:main={!r.linked}>{repoName(r.path)}</span>
                {#if r.linked}<span class="dim small ellipsis">{repoName(r.main)}</span>{/if}
              </div>
            </td>
            <td class="branch">
              {#if s?.error}
                <span class="err ellipsis">⚠ {s.error}</span>
              {:else}
                <span class="mono">⎇ {s?.branch ?? r.branch ?? '…'}</span>
                {#if s?.upstream}<span class="dim small"> → {s.upstream}</span>
                {:else if s && r.branch}<span class="dim small"> no upstream</span>{/if}
              {/if}
            </td>
            <td class="num">
              {#if s?.conflicts}<span class="badge conflict" title="Conflicts">!{s.conflicts}</span>{/if}
              {#if s && s.changes > s.conflicts}<span class="badge" title="Changed files">{s.changes - s.conflicts}</span>{/if}
            </td>
            <td class="num ab">
              {#if s?.ahead}<span title="Ahead (to push)">↑{s.ahead}</span>{/if}
              {#if s?.behind}<span title="Behind (to pull)">↓{s.behind}</span>{/if}
            </td>
            <td>{#if s?.state}<span class="state">{s.state}</span>{/if}</td>
            <td class="muted small nowrap">{r.d?.lastCommit ? fmtDate(r.d.lastCommit) : ''}</td>
            <td class="note small">
              {#if r.note}
                <span class="ellipsis" class:err={r.note.outcome === 'error'} class:dim={r.note.outcome !== 'error'} title={r.note.message}>
                  {r.note.outcome === 'error' ? 'failed' : 'skipped'}: {r.note.message.split('\n')[0]}
                </span>
              {/if}
            </td>
            <td class="acts">
              <button class="flat" onclick={() => openRow(r)} title="Open (double-click the row)">Open</button>
              <button class="flat" disabled={!!app.bulk} onclick={() => fetchOne(r.path)} title="Fetch all remotes">Fetch</button>
              <button class="flat" disabled={!!app.bulk} onclick={() => pullOne(r.path)} title="Fetch, then fast-forward if that is safe">Pull</button>
              <button class="flat" disabled={!base} onclick={() => compareRow(r)} title={base ? `Compare ${r.branch ?? 'HEAD'} with ${base} (changes since the merge base)` : 'No main/master branch to compare with'}>Compare</button>
              <button class="flat" disabled={!!s?.error} onclick={() => reviewWorktree(r.path)} title="Review Changes: everything since it forked from {r.d?.base ?? 'the base branch'}, uncommitted and untracked files included, with Viewed marks">Review</button>
              <button class="flat" onclick={() => openInEditor([r.path])} title="Open in Editor">Editor</button>
              {#if r.linked}<button class="flat" disabled={!!s?.error} onclick={() => finishWorktree(r.path)} title="Finish Worktree: merge, squash or rebase its branch into the base branch, then remove the worktree and delete the branch">Finish…</button>{/if}
            </td>
          </tr>
        {:else}
          <tr><td colspan="9" class="dim empty-row">No repositories in this workspace yet.</td></tr>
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
    color: var(--accent);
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
    color: var(--accent);
  }
  .branch {
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ab {
    color: var(--accent);
    font-size: 11.5px;
  }
  .ab span + span {
    margin-left: 4px;
  }
  .state {
    font-size: 10px;
    color: var(--warn);
    text-transform: uppercase;
  }
  .err {
    color: var(--danger);
  }
  .badge.conflict {
    background: var(--danger);
    color: #fff;
    border-color: var(--danger);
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
  .acts button:hover:not(:disabled) {
    color: var(--fg);
  }
  .empty-row {
    padding: 14px;
  }
  .spin {
    display: inline-block;
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
