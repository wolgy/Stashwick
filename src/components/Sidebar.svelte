<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog'
  import {
    app, workspace, repoName, selectRepo, selectWorkspace, addRepoPaths, removeRepo, newWorkspace,
    saveConfig, showMenu, promptText, confirm, toast, openInEditor, modLabel, dialog, listedRepo, samePath, visibleWorktrees,
  } from '../lib/store.svelte'
  import { api, type Worktree } from '../lib/api'
  import { removeWorktree, lockWorktree, cloneRepository, initRepository, fetchWorkspace, pullWorkspace, reviewWorktree, finishWorktree } from '../lib/actions'

  let filter = $state('')
  const ws = $derived(workspace())
  const matches = (p: string) => repoName(p).toLowerCase().includes(filter.toLowerCase())
  // the active worktree is always shown, even inside a hidden folder
  const worktreesOf = (r: string) => visibleWorktrees(r)
  /** last Fetch All / Pull All failed here */
  const bulkError = (p: string) => (app.bulkNotes[p]?.outcome === 'error' ? app.bulkNotes[p].message : null)
  // a repo matches the filter by its own name or one of its worktrees'
  const repos = $derived(ws.repos.filter((r) => !filter || matches(r) || worktreesOf(r).some((w) => matches(w.path))))
  const active = $derived(app.config.activeRepo)
  /** list entry that is active: the active repo itself, or the main checkout of the active linked worktree */
  const activeEntry = $derived(listedRepo(active))
  const isActive = (p: string) => !!active && samePath(active, p)

  function shownWorktrees(r: string) {
    const all = worktreesOf(r)
    const open = !app.config.collapsedRepos.includes(r)
    // folded away, the active worktree (if any) stays visible
    return all.filter((w) => (open || isActive(w.path)) && (!filter || matches(r) || matches(w.path)))
  }
  function toggleCollapsed(e: MouseEvent, r: string) {
    e.stopPropagation()
    const c = app.config.collapsedRepos
    app.config.collapsedRepos = c.includes(r) ? c.filter((x) => x !== r) : [...c, r]
    saveConfig()
  }
  function openWt(w: Worktree) {
    if (w.prunable !== null) return toast('error', `Worktree folder is missing: ${w.path}\nUse Worktrees… → Prune to clean it up.`)
    selectRepo(w.path)
  }
  function wtMenu(e: MouseEvent, main: string, w: Worktree) {
    const gone = w.prunable !== null
    showMenu(e, [
      { label: 'Open', disabled: gone || isActive(w.path), action: () => openWt(w) },
      { label: 'Open in Editor', disabled: gone, action: () => openInEditor([w.path]) },
      { label: 'Copy Path', action: () => navigator.clipboard.writeText(w.path) },
      '-',
      { label: 'Review Changes', disabled: gone, action: () => reviewWorktree(w.path) },
      { label: 'Finish Worktree…', disabled: gone, action: () => finishWorktree(w.path) },
      '-',
      // the worktree actions run against the active repo; make it this repo first
      { label: w.locked !== null ? 'Unlock' : 'Lock…', action: () => { if (!isActive(w.path)) selectRepo(main); lockWorktree(w) } },
      { label: 'Worktrees…', action: () => { if (!isActive(w.path)) selectRepo(main); app.worktreesOpen = true } },
      '-',
      { label: 'Remove…', danger: true, action: () => { if (!isActive(w.path)) selectRepo(main); removeWorktree(w) } },
    ])
  }

  // ───── drag to reorder (pointer events: HTML5 drag & drop is unreliable in the webview) ─────
  let listEl = $state<HTMLDivElement>()
  let drag = $state<{ path: string; startY: number; active: boolean; to: number } | null>(null)
  let suppressClick = false
  function dragStart(e: PointerEvent, path: string) {
    if (e.button !== 0 || filter) return
    drag = { path, startY: e.clientY, active: false, to: ws.repos.indexOf(path) }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }
  function dragMove(e: PointerEvent) {
    if (!drag || !listEl) return
    if (!drag.active && Math.abs(e.clientY - drag.startY) < 5) return
    drag.active = true
    // insertion index: before the first item whose middle is below the pointer
    const items = [...listEl.querySelectorAll<HTMLElement>('.entry')]
    let to = items.length
    for (let i = 0; i < items.length; i++) {
      const r = items[i].getBoundingClientRect()
      if (e.clientY < r.top + r.height / 2) {
        to = i
        break
      }
    }
    drag.to = to
    const lr = listEl.getBoundingClientRect()
    if (e.clientY < lr.top + 20) listEl.scrollTop -= 8
    else if (e.clientY > lr.bottom - 20) listEl.scrollTop += 8
  }
  function dragEnd() {
    if (!drag) return
    const { path, active, to } = drag
    drag = null
    if (!active) return
    suppressClick = true
    setTimeout(() => (suppressClick = false))
    const from = ws.repos.indexOf(path)
    if (from < 0) return
    const list = [...ws.repos]
    list.splice(from, 1)
    list.splice(to > from ? to - 1 : to, 0, path)
    if (list.some((p, i) => p !== ws.repos[i])) {
      ws.repos = list
      saveConfig()
    }
  }

  async function sortRepos(by: 'name' | 'path' | 'activity') {
    if (by === 'activity') {
      // fresh numbers: the sidebar summaries may be up to 30 s old
      const t: Record<string, number> = {}
      try {
        for (const s of await api.summaries(ws.repos)) t[s.path] = s.lastActivity
      } catch (e) {
        return toast('error', String(e))
      }
      ws.repos = [...ws.repos].sort((a, b) => (t[b] ?? 0) - (t[a] ?? 0) || repoName(a).localeCompare(repoName(b)))
    } else {
      const key = (p: string) => (by === 'name' ? repoName(p) : p).toLowerCase()
      ws.repos = [...ws.repos].sort((a, b) => key(a).localeCompare(key(b)))
    }
    saveConfig()
  }

  async function addRepo() {
    const sel = await open({ directory: true, multiple: true, title: 'Add Git repositories' })
    if (!sel) return
    await addRepoPaths(Array.isArray(sel) ? sel : [sel])
  }

  async function scanFolder() {
    const dir = await open({ directory: true, title: 'Scan a folder for Git repositories' })
    if (!dir || Array.isArray(dir)) return
    const found = await api.scanRepos(dir, 3)
    if (!found.length) return toast('info', 'No Git repositories found (searched 3 levels deep).')
    const r = await pickRepos(found)
    if (r?.length) await addRepoPaths(r)
  }

  async function pickRepos(found: string[]) {
    const res = await dialog({
      title: `Found ${found.length} repositories`,
      message: 'Select the repositories to add to this workspace:',
      fields: found.map((f, i) => ({ key: String(i), label: f, type: 'checkbox' as const, value: !ws.repos.includes(f) })),
      ok: 'Add selected',
    })
    return res ? found.filter((_, i) => res[String(i)]) : null
  }

  function wsMenu(e: MouseEvent) {
    showMenu(e, [
      ...app.config.workspaces.map((w) => ({
        label: (w.id === ws.id ? '✓ ' : '   ') + `${w.name}  (${w.repos.length})`,
        action: () => selectWorkspace(w.id),
      })),
      '-',
      { label: 'Workspace Overview', disabled: !ws.repos.length, action: () => { app.overview = true; app.view = 'overview' } },
      { label: 'Fetch All Repositories', shortcut: `${modLabel}Shift+F`, disabled: !ws.repos.length || !!app.bulk, action: fetchWorkspace },
      { label: 'Pull All (Fast-Forward Only)', shortcut: `${modLabel}Shift+T`, disabled: !ws.repos.length || !!app.bulk, action: pullWorkspace },
      '-',
      {
        label: 'New Workspace…',
        action: async () => {
          const n = await promptText('New Workspace', 'Name')
          if (n) newWorkspace(n)
        },
      },
      { label: 'Sort Repositories by Name', disabled: ws.repos.length < 2, action: () => sortRepos('name') },
      { label: 'Sort Repositories by Path', disabled: ws.repos.length < 2, action: () => sortRepos('path') },
      { label: 'Sort Repositories by Last Modified', disabled: ws.repos.length < 2, action: () => sortRepos('activity') },
      '-',
      {
        label: 'Rename Workspace…',
        action: async () => {
          const n = await promptText('Rename Workspace', 'Name', ws.name)
          if (n) {
            ws.name = n
            saveConfig()
          }
        },
      },
      {
        label: 'Delete Workspace',
        danger: true,
        disabled: app.config.workspaces.length < 2,
        action: async () => {
          if (!(await confirm('Delete Workspace', `Delete workspace "${ws.name}"? Repositories on disk are not touched.`, 'Delete', true))) return
          app.config.workspaces = app.config.workspaces.filter((w) => w.id !== ws.id)
          selectWorkspace(app.config.workspaces[0].id)
        },
      },
    ])
  }

  function repoMenu(e: MouseEvent, path: string) {
    const others = app.config.workspaces.filter((w) => w.id !== ws.id)
    showMenu(e, [
      { label: 'Open in Editor', action: () => { selectRepo(path); openInEditor([path]) } },
      { label: 'Copy Path', action: () => navigator.clipboard.writeText(path) },
      { label: 'Worktrees…', action: () => { selectRepo(path); app.worktreesOpen = true } },
      { label: 'Remotes…', action: () => { selectRepo(path); app.remotesOpen = true } },
      '-',
      ...others.map((w) => ({
        label: `Move to "${w.name}"`,
        action: () => {
          if (!w.repos.includes(path)) w.repos.push(path)
          removeRepo(path)
        },
      })),
      ...others.map((w) => ({
        label: `Also add to "${w.name}"`,
        action: () => {
          if (!w.repos.includes(path)) w.repos.push(path)
          saveConfig()
        },
      })),
      ...(others.length ? ['-' as const] : []),
      { label: 'Move to Top', disabled: ws.repos.indexOf(path) === 0, action: () => move(path, -ws.repos.length) },
      { label: 'Move Up', disabled: ws.repos.indexOf(path) === 0, action: () => move(path, -1) },
      { label: 'Move Down', disabled: ws.repos.indexOf(path) === ws.repos.length - 1, action: () => move(path, 1) },
      { label: 'Move to Bottom', disabled: ws.repos.indexOf(path) === ws.repos.length - 1, action: () => move(path, ws.repos.length) },
      '-',
      { label: 'Remove from Workspace', danger: true, action: () => removeRepo(path) },
    ])
  }

  function move(path: string, d: number) {
    const i = ws.repos.indexOf(path)
    const j = Math.max(0, Math.min(ws.repos.length - 1, i + d))
    if (i < 0 || j === i) return
    const list = [...ws.repos]
    list.splice(i, 1)
    list.splice(j, 0, path)
    ws.repos = list
    saveConfig()
  }
</script>

<aside class="sidebar">
  <button class="ws flat" onclick={wsMenu} title="Switch workspace">
    <span class="ws-label dim">WORKSPACE</span>
    <span class="row"><span class="grow ellipsis ws-name">{ws.name}</span><span class="dim">▾</span></span>
  </button>
  {#if app.bulk}
    <div class="bulk row dim" title="{app.bulk.title}: {app.bulk.done} of {app.bulk.total} done">
      <span class="ellipsis grow">{app.bulk.title}…</span><span>{app.bulk.done}/{app.bulk.total}</span>
    </div>
  {/if}

  <div class="search">
    <input type="text" placeholder="Filter repositories" bind:value={filter} spellcheck="false" />
  </div>

  <div class="list" bind:this={listEl} class:dragging={drag?.active}>
    {#each repos as path, i (path)}
      {@const s = app.summaries[path]}
      {@const wts = shownWorktrees(path)}
      {@const nWt = worktreesOf(path).length}
      {@const folded = app.config.collapsedRepos.includes(path)}
      <div
        class="entry"
        class:drop-before={drag?.active && drag.to === i}
        class:drop-after={drag?.active && drag.to === repos.length && i === repos.length - 1}
        class:dragged={drag?.active && drag.path === path}
      >
      <button
        class="repo"
        class:active={isActive(path)}
        class:parent-active={!isActive(path) && activeEntry === path}
        onclick={() => !suppressClick && selectRepo(path)}
        onpointerdown={(e) => dragStart(e, path)}
        onpointermove={dragMove}
        onpointerup={dragEnd}
        onpointercancel={() => (drag = null)}
        oncontextmenu={(e) => repoMenu(e, path)}
        title={path + (i < 9 ? `\n${modLabel}${i + 1}` : '') + (filter ? '' : '\nDrag to reorder')}
      >
        <div class="row">
          {#if nWt}
            <span
              class="fold"
              role="button"
              tabindex="-1"
              title={folded ? `Show ${nWt} worktree${nWt === 1 ? '' : 's'}` : 'Hide worktrees'}
              onclick={(e) => toggleCollapsed(e, path)}
              onpointerdown={(e) => e.stopPropagation()}
              onkeydown={() => {}}
            >{folded ? '▸' : '▾'}</span>
          {/if}
          <span class="name grow ellipsis">{repoName(path)}</span>
          {#if folded && nWt}<span class="wt dim" title="{nWt} linked worktree{nWt === 1 ? '' : 's'}">⧉{nWt}</span>{/if}
          {#if s?.linked}<span class="wt" title="Linked worktree">⧉</span>{/if}
          {#if app.bulk?.pending.includes(path)}<span class="dim" title="{app.bulk.title}…">⋯</span>{/if}
          {#if bulkError(path)}<span class="err" title={`Fetch / Pull failed (details in the Console):\n${bulkError(path)}`}>⚠</span>{/if}
          {#if s?.conflicts}<span class="badge conflict" title="Conflicts">!{s.conflicts}</span>
          {:else if s?.changes}<span class="badge" title="Changed files">{s.changes}</span>{/if}
        </div>
        <div class="row sub">
          {#if s?.error}
            <span class="err ellipsis grow">⚠ {s.error}</span>
          {:else}
            <span class="branch ellipsis grow">⎇ {s?.branch ?? '…'}</span>
            {#if s?.state}<span class="state">{s.state}</span>{/if}
            {#if s?.ahead}<span class="ab" title="Ahead">↑{s.ahead}</span>{/if}
            {#if s?.behind}<span class="ab" title="Behind">↓{s.behind}</span>{/if}
          {/if}
        </div>
      </button>
      {#each wts as w (w.path)}
        {@const ws_ = app.summaries[w.path]}
        {@const gone = w.prunable !== null}
        <button
          class="repo wtrow"
          class:active={isActive(w.path)}
          class:gone
          onclick={() => openWt(w)}
          oncontextmenu={(e) => wtMenu(e, path, w)}
          title={w.path + (gone ? '\nFolder is missing (prunable)' : '') + (w.locked !== null ? `\nLocked${w.locked ? `: ${w.locked}` : ''}` : '')}
        >
          <div class="row">
            <span class="wt">⧉</span>
            <span class="name ellipsis grow">{repoName(w.path)}</span>
            {#if w.locked !== null}<span class="dim" title="Locked">🔒</span>{/if}
            {#if app.bulk?.pending.includes(w.path)}<span class="dim" title="{app.bulk.title}…">⋯</span>{/if}
            {#if bulkError(w.path)}<span class="err" title={`Pull failed (details in the Console):\n${bulkError(w.path)}`}>⚠</span>{/if}
            {#if ws_?.conflicts}<span class="badge conflict" title="Conflicts">!{ws_.conflicts}</span>
            {:else if ws_?.changes}<span class="badge" title="Changed files">{ws_.changes}</span>{/if}
          </div>
          <div class="row sub">
            {#if gone}
              <span class="err ellipsis grow">missing</span>
            {:else}
              <span class="branch ellipsis grow">⎇ {w.branch ?? (w.head ? `(${w.head.slice(0, 8)})` : '…')}</span>
              {#if ws_?.state}<span class="state">{ws_.state}</span>{/if}
              {#if ws_?.ahead}<span class="ab" title="Ahead">↑{ws_.ahead}</span>{/if}
              {#if ws_?.behind}<span class="ab" title="Behind">↓{ws_.behind}</span>{/if}
            {/if}
          </div>
        </button>
      {/each}
      </div>
    {:else}
      <div class="hint dim">
        {#if filter}No match.{:else}No repositories in this workspace yet.{/if}
      </div>
    {/each}
  </div>

  <div class="actions">
    <button onclick={addRepo}>+ Add Repository</button>
    <button class="flat" disabled={!!app.busy} onclick={cloneRepository} title="Clone Repository…">Clone…</button>
    <button class="flat" disabled={!!app.busy} onclick={initRepository} title="Init Repository… (git init in a folder)">Init…</button>
    <button class="flat" onclick={scanFolder} title="Find all repositories inside a folder">Scan Folder…</button>
  </div>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--panel);
    min-width: 0;
  }
  .ws {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    text-align: left;
    margin: 6px;
    padding: 6px 8px;
    border-radius: 6px;
  }
  .ws-label {
    font-size: 10px;
    letter-spacing: 0.06em;
  }
  .ws-name {
    font-weight: 600;
    font-size: 14px;
  }
  .search {
    padding: 0 8px 6px;
  }
  .bulk {
    margin: -4px 14px 6px;
    font-size: 11.5px;
  }
  .search input {
    width: 100%;
  }
  .list {
    flex: 1;
    overflow-y: auto;
    padding: 0 6px;
  }
  .repo {
    display: block;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    border-radius: 6px;
    padding: 6px 8px;
    margin-bottom: 2px;
  }
  .repo:hover {
    background: var(--hover);
  }
  .repo.active {
    background: var(--sel);
  }
  .repo.parent-active {
    background: var(--hover);
  }
  .entry {
    margin-bottom: 2px;
  }
  .entry.drop-before {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .entry.drop-after {
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .entry.dragged {
    opacity: 0.5;
  }
  .fold {
    width: 12px;
    margin-left: -4px;
    color: var(--fg2);
    font-size: 10px;
    cursor: pointer;
  }
  .list.dragging {
    cursor: grabbing;
  }
  .repo.wtrow {
    padding: 3px 8px 3px 22px;
    gap: 4px;
  }
  .wtrow .name {
    font-weight: 400;
  }
  .wtrow.gone {
    opacity: 0.6;
  }
  .name {
    font-weight: 500;
  }
  .sub {
    font-size: 11.5px;
    color: var(--fg2);
    margin-top: 1px;
  }
  .branch {
    font-family: var(--mono);
    font-size: 11px;
  }
  .wt {
    color: var(--accent);
    font-size: 12px;
  }
  .ab {
    font-size: 11px;
    color: var(--accent);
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
  .hint {
    padding: 14px 8px;
    font-size: 12px;
  }
  .actions {
    display: flex;
    gap: 4px;
    padding: 8px;
    border-top: 1px solid var(--border);
    flex-wrap: wrap;
  }
</style>
