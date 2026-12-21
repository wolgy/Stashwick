<script lang="ts">
  import { open } from '@tauri-apps/plugin-dialog'
  import {
    app,
    workspace,
    setActiveRepo,
    selectWorkspace,
    addRepoPaths,
    removeRepo,
    newWorkspace,
    saveConfig,
    showMenu,
    promptText,
    confirm,
    toast,
    openInEditor,
    openInTerminal,
    dialog,
    listedRepo,
    visibleWorktrees,
    refreshSummaries,
    setCopySource,
    toggleSidebar,
  } from '../lib/store.svelte'
  import Icon from './Icon.svelte'
  import { api, type Worktree } from '../lib/api'
  import { summaryBranch, modLabel, headLabel, changesLabel, stateLabel } from '../lib/ui'
  import { samePath, repoName } from '../lib/paths'
  import { formatLocale, t } from '../lib/i18n'
  import { cloneRepository, initRepository, editIssueLinks } from '../lib/actions'
  import { removeWorktree, lockWorktree } from '../lib/worktreeActions'
  import { fetchWorkspace, pullWorkspace } from '../lib/syncActions'
  import { worktreeMenuItems, copyItems } from '../lib/menus'
  import {
    groupRepos,
    numberedRepos,
    reposIn,
    sectionIdOf,
    placeRepo,
    setSection,
    moveInSection,
    moveSection,
    addSection,
    deleteSection,
    foldState,
    setAllFolded,
    type Section,
  } from '../lib/sections'

  let filter = $state('')
  const ws = $derived(workspace())
  const matches = (p: string) => repoName(p).toLowerCase().includes(filter.toLowerCase())
  /** last Fetch All / Pull All failed here */
  const bulkError = (p: string) => (app.bulkNotes[p]?.outcome === 'error' ? app.bulkNotes[p].message : null)
  // a repo matches the filter by its own name or one of its worktrees'
  const shown = (r: string) => !filter || matches(r) || visibleWorktrees(r).some((w) => matches(w.path))
  const active = $derived(app.config.activeRepo)
  /** list entry that is active: the active repo itself, or the main checkout of the active linked worktree */
  const activeEntry = $derived(listedRepo(active))

  // ───── sections (see sections.ts): a workspace without any shows just its repositories ─────
  /** sectionId: the section it heads or is in (null: none) */
  type Row =
    /** attention: counted for a folded section only (its header shows it) */
    | { kind: 'section'; sectionId: string; section: Section; count: number; folded: boolean; attention: number }
    | { kind: 'repo'; sectionId: string | null; path: string }
  /** what needs a look (as the Overview's dot, behind or worse): shown on a folded section's header */
  const needsAttention = (p: string) => {
    const s = app.summaries[p]
    return !!(s?.error || s?.conflicts || s?.state || s?.behind || bulkError(p))
  }
  /** The list's rows in order: the repositories in no section, then each section's header and repositories. */
  const rows = $derived.by(() => {
    const out: Row[] = []
    for (const g of groupRepos(ws)) {
      const hits = g.repos.filter(shown)
      const sectionId = g.section?.id ?? null
      // filtering: only the sections with a match, unfolded
      const folded = !!g.section?.collapsed && !filter
      if (g.section) {
        if (filter && !hits.length) continue
        const attention = folded ? g.repos.flatMap((r) => [r, ...visibleWorktrees(r).map((w) => w.path)]).filter(needsAttention).length : 0
        out.push({ kind: 'section', sectionId: g.section.id, section: g.section, count: g.repos.length, folded, attention })
      }
      // folded away, the active repository (if any) stays visible
      for (const r of hits) if (!folded || r === activeEntry) out.push({ kind: 'repo', sectionId, path: r })
    }
    return out
  })
  const hasRepos = $derived(rows.some((r) => r.kind === 'repo'))
  /** the repositories Ctrl/⌘+1…9 switch to (as App.svelte numbers them) */
  const numbered = $derived(numberedRepos(ws).slice(0, 9))

  function toggleSection(sec: Section) {
    sec.collapsed = !sec.collapsed
    saveConfig()
  }

  /** Ask for a new section's name and add it (null: cancelled). */
  async function newSection() {
    const n = await promptText(t('sidebar.newSectionTitle'), t('sidebar.sectionName'))
    return n ? addSection(ws, n) : null
  }

  /** The repository menu's Move to Section…: a new section's name when there is none yet, else pick one or name a new one. */
  async function moveToSection(path: string) {
    let id: string | null
    if (!ws.sections?.length) {
      id = await newSection()
      if (!id) return
    } else {
      const res = await dialog({
        title: t('sidebar.moveToSectionTitle', { repo: repoName(path) }),
        fields: [
          {
            key: 'section',
            label: t('sidebar.section'),
            type: 'select',
            value: sectionIdOf(ws, path) ?? '',
            options: [{ value: '', label: t('sidebar.noSection') }, ...ws.sections.map((x) => ({ value: x.id, label: x.name }))],
          },
          { key: 'name', label: t('sidebar.orNewSection'), type: 'text', value: '' },
        ],
        ok: t('sidebar.move'),
      })
      if (!res) return
      const name = String(res.name ?? '').trim()
      // a name already in use picks that section rather than adding a second one
      id = name ? (ws.sections.find((x) => x.name === name)?.id ?? addSection(ws, name)) : String(res.section) || null
    }
    if (setSection(ws, path, id)) saveConfig()
  }

  function sectionMenu(e: MouseEvent, sec: Section) {
    const list = ws.sections ?? []
    const i = list.indexOf(sec)
    const n = reposIn(ws, sec.id).length
    const move = (d: number) => {
      moveSection(ws, sec.id, d)
      saveConfig()
    }
    showMenu(e, [
      {
        label: t('sidebar.sectionOverview'),
        disabled: !n,
        action: () => {
          app.overviewSection = sec.id
          app.overview = true
          app.view = 'overview'
        },
      },
      { label: t('sidebar.fetchSection'), disabled: !n || !!app.bulk, action: () => fetchWorkspace(sec.id) },
      { label: t('sidebar.pullSection'), disabled: !n || !!app.bulk, action: () => pullWorkspace(sec.id) },
      '-',
      {
        label: t('sidebar.renameSection'),
        action: async () => {
          const name = await promptText(t('sidebar.renameSectionTitle'), t('sidebar.sectionName'), sec.name)
          if (name) {
            sec.name = name
            saveConfig()
          }
        },
      },
      { label: t('sidebar.moveSectionUp'), disabled: i <= 0, action: () => move(-1) },
      { label: t('sidebar.moveSectionDown'), disabled: i >= list.length - 1, action: () => move(1) },
      '-',
      {
        label: t('sidebar.deleteSection'),
        danger: true,
        action: () => {
          deleteSection(ws, sec.id)
          saveConfig()
        },
      },
    ])
  }
  const isActive = (p: string) => !!active && samePath(active, p)
  // rows other than the active one aren't watched: say when their counts were read
  const changesTitle = (p: string) => {
    const at = app.summaryAt[p]
    return isActive(p) || !at
      ? t('sidebar.changedFiles')
      : t('sidebar.changedFilesAsOf', { time: new Date(at).toLocaleTimeString(formatLocale()) })
  }

  function shownWorktrees(r: string) {
    // the active worktree is always shown, even inside a hidden folder
    const all = visibleWorktrees(r)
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
  function wtMenu(e: MouseEvent, main: string, w: Worktree) {
    showMenu(
      e,
      worktreeMenuItems(w.path, {
        open: { label: t('common.open'), disabled: isActive(w.path), action: () => setActiveRepo(w.path) },
        branch: w.branch,
        tail: [
          '-',
          // the worktree actions run against the active repo; make it this repo first
          {
            label: w.locked !== null ? t('sidebar.unlock') : t('sidebar.lock'),
            action: () => {
              if (!isActive(w.path)) setActiveRepo(main)
              lockWorktree(w)
            },
          },
          {
            label: t('sidebar.worktrees'),
            action: () => {
              if (!isActive(w.path)) setActiveRepo(main)
              app.worktreesOpen = true
            },
          },
          '-',
          {
            label: t('sidebar.removeWorktree'),
            danger: true,
            action: () => {
              if (!isActive(w.path)) setActiveRepo(main)
              removeWorktree(w)
            },
          },
        ],
      }),
    )
  }

  // ───── drag to reorder (pointer events: HTML5 drag & drop is unreliable in the webview) ─────
  let listEl = $state<HTMLDivElement>()
  /** to: the gap among the rows it would land in (0 = before the first row) */
  let drag = $state<{ path: string; startY: number; active: boolean; to: number } | null>(null)
  let suppressClick = false
  function dragStart(e: PointerEvent, path: string) {
    if (e.button !== 0 || filter) return
    drag = { path, startY: e.clientY, active: false, to: rows.findIndex((r) => r.kind === 'repo' && r.path === path) }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }
  function dragMove(e: PointerEvent) {
    if (!drag || !listEl) return
    if (!drag.active && Math.abs(e.clientY - drag.startY) < 5) return
    drag.active = true
    // insertion index: before the first item whose middle is below the pointer
    const items = [...listEl.querySelectorAll<HTMLElement>('[data-row]')]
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
    // the rows around the gap, without the dragged repository itself
    const from = rows.findIndex((r) => r.kind === 'repo' && r.path === path)
    // dropped back next to itself: nothing to move (else a folded section's hidden order could change)
    if (from < 0 || to === from || to === from + 1) return
    const others = rows.filter((_, i) => i !== from)
    const at = to > from ? to - 1 : to
    const prev = others[at - 1]
    const next = others[at]
    // it goes into the section of the row above (a header: that section; nothing: no section)
    const id = prev?.sectionId ?? null
    const before = next?.kind === 'repo' && next.sectionId === id ? next.path : null
    if (placeRepo(ws, path, id, before)) saveConfig()
  }

  async function sortRepos(by: 'name' | 'path' | 'activity') {
    if (by === 'activity') {
      if (ws.repos.some((r) => !app.summaries[r])) await refreshSummaries()
      const at = (r: string) => app.summaries[r]?.lastActivity ?? 0
      ws.repos = [...ws.repos].sort((a, b) => at(b) - at(a) || repoName(a).localeCompare(repoName(b)))
    } else {
      const key = (p: string) => (by === 'name' ? repoName(p) : p).toLowerCase()
      ws.repos = [...ws.repos].sort((a, b) => key(a).localeCompare(key(b)))
    }
    saveConfig()
  }

  async function addRepo() {
    const sel = await open({ directory: true, multiple: true, title: t('sidebar.addReposDialog') })
    if (!sel) return
    await addRepoPaths(Array.isArray(sel) ? sel : [sel])
  }

  /** The ⋯ button beside Add Repository: the other ways to get repositories into the workspace */
  function addMenu(e: MouseEvent) {
    showMenu(e, [
      { label: t('sidebar.cloneTitle'), disabled: !!app.busy, action: cloneRepository },
      { label: t('sidebar.initTitle'), disabled: !!app.busy, action: initRepository },
      '-',
      { label: t('sidebar.scanFolder'), action: scanFolder },
    ])
  }

  async function scanFolder() {
    const dir = await open({ directory: true, title: t('sidebar.scanFolderDialog') })
    if (!dir || Array.isArray(dir)) return
    const found = await api.scanRepos(dir, 3)
    if (!found.length) return toast('info', t('sidebar.noReposFound'))
    const r = await pickRepos(found)
    if (r?.length) await addRepoPaths(r)
  }

  async function pickRepos(found: string[]) {
    const res = await dialog({
      title: t('sidebar.foundRepos', { count: found.length }),
      message: t('sidebar.pickReposMessage'),
      fields: found.map((f, i) => ({ key: String(i), label: f, type: 'checkbox' as const, value: !ws.repos.includes(f) })),
      ok: t('sidebar.addSelected'),
    })
    return res ? found.filter((_, i) => res[String(i)]) : null
  }

  /** Collapse All / Expand All: every section and every repository's worktree rows of this workspace */
  function foldAll(fold: boolean) {
    app.config.collapsedRepos = setAllFolded(ws, app.config.collapsedRepos, fold)
    saveConfig()
  }

  function wsMenu(e: MouseEvent) {
    const fs = foldState(ws, app.config.collapsedRepos, (r) => visibleWorktrees(r).length > 0)
    showMenu(e, [
      ...app.config.workspaces.map((w) => ({
        label: (w.id === ws.id ? '✓ ' : '   ') + `${w.name}  (${w.repos.length})`,
        action: () => selectWorkspace(w.id),
      })),
      '-',
      {
        label: t('sidebar.workspaceOverview'),
        disabled: !ws.repos.length,
        action: () => {
          app.overviewSection = null
          app.overview = true
          app.view = 'overview'
        },
      },
      {
        label: t('sidebar.fetchAll'),
        shortcut: `${modLabel}Shift+F`,
        disabled: !ws.repos.length || !!app.bulk,
        action: () => fetchWorkspace(),
      },
      {
        label: t('sidebar.pullAll'),
        shortcut: `${modLabel}Shift+T`,
        disabled: !ws.repos.length || !!app.bulk,
        action: () => pullWorkspace(),
      },
      '-',
      {
        label: t('sidebar.newWorkspace'),
        action: async () => {
          const n = await promptText(t('sidebar.newWorkspaceTitle'), t('sidebar.workspaceName'))
          if (n) newWorkspace(n)
        },
      },
      ...(ws.sections?.length ? [{ label: t('sidebar.newSection'), action: () => newSection().then((id) => id && saveConfig()) }] : []),
      { label: t('sidebar.sortByName'), disabled: ws.repos.length < 2, action: () => sortRepos('name') },
      { label: t('sidebar.sortByPath'), disabled: ws.repos.length < 2, action: () => sortRepos('path') },
      { label: t('sidebar.sortByLastModified'), disabled: ws.repos.length < 2, action: () => sortRepos('activity') },
      '-',
      { label: t('sidebar.collapseAll'), disabled: !fs.canFold, action: () => foldAll(true) },
      { label: t('sidebar.expandAll'), disabled: !fs.canUnfold, action: () => foldAll(false) },
      '-',
      {
        label: t('sidebar.renameWorkspace'),
        action: async () => {
          const n = await promptText(t('sidebar.renameWorkspaceTitle'), t('sidebar.workspaceName'), ws.name)
          if (n) {
            ws.name = n
            saveConfig()
          }
        },
      },
      {
        label: t('sidebar.deleteWorkspace'),
        danger: true,
        disabled: app.config.workspaces.length < 2,
        action: async () => {
          if (
            !(await confirm(t('sidebar.deleteWorkspace'), t('sidebar.deleteWorkspaceConfirm', { name: ws.name }), t('common.delete'), true))
          )
            return
          app.config.workspaces = app.config.workspaces.filter((w) => w.id !== ws.id)
          selectWorkspace(app.config.workspaces[0].id)
        },
      },
    ])
  }

  function repoMenu(e: MouseEvent, path: string) {
    const others = app.config.workspaces.filter((w) => w.id !== ws.id)
    const sibs = reposIn(ws, sectionIdOf(ws, path))
    const first = sibs.indexOf(path) === 0
    const last = sibs.indexOf(path) === sibs.length - 1
    showMenu(e, [
      {
        label: t('sidebar.openInEditor'),
        action: () => {
          setActiveRepo(path)
          openInEditor([path])
        },
      },
      { label: t('sidebar.openInTerminal'), action: () => openInTerminal(path) },
      ...copyItems(path, summaryBranch(app.summaries[path]?.branch)),
      '-',
      {
        label: t('sidebar.worktrees'),
        action: () => {
          setActiveRepo(path)
          app.worktreesOpen = true
        },
      },
      {
        label: t('sidebar.remotes'),
        action: () => {
          setActiveRepo(path)
          app.remotesOpen = true
        },
      },
      { label: t('sidebar.issueLinks'), action: () => editIssueLinks(path) },
      '-',
      ...others.map((w) => ({
        label: t('sidebar.moveToWorkspace', { workspace: w.name }),
        action: () => {
          if (!w.repos.includes(path)) w.repos.push(path)
          removeRepo(path)
        },
      })),
      ...others.map((w) => ({
        label: t('sidebar.alsoAddToWorkspace', { workspace: w.name }),
        action: () => {
          if (!w.repos.includes(path)) w.repos.push(path)
          saveConfig()
        },
      })),
      ...(others.length ? ['-' as const] : []),
      { label: t('sidebar.moveToSection'), action: () => moveToSection(path) },
      // within its section
      { label: t('sidebar.moveToTop'), disabled: first, action: () => move(path, -ws.repos.length) },
      { label: t('sidebar.moveUp'), disabled: first, action: () => move(path, -1) },
      { label: t('sidebar.moveDown'), disabled: last, action: () => move(path, 1) },
      { label: t('sidebar.moveToBottom'), disabled: last, action: () => move(path, ws.repos.length) },
      '-',
      { label: t('sidebar.removeFromWorkspace'), danger: true, action: () => removeRepo(path) },
    ])
  }

  function move(path: string, d: number) {
    if (moveInSection(ws, path, d)) saveConfig()
  }
</script>

<aside class="sidebar">
  <div class="top row">
    <button class="ws flat" onclick={wsMenu} title={t('sidebar.switchWorkspace')}>
      <span class="ws-label dim">{t('sidebar.workspaceCaption')}</span>
      <span class="row"><span class="grow ellipsis ws-name">{ws.name}</span><span class="dim">▾</span></span>
    </button>
    <button class="flat hide" onclick={toggleSidebar} title={t('sidebar.hideSidebar', { shortcut: `${modLabel}\\` })}>
      <Icon name="sidebar" />
    </button>
  </div>
  {#if app.bulk}
    <div class="bulk row dim" title={t('sidebar.bulkProgress', { title: app.bulk.title, done: app.bulk.done, total: app.bulk.total })}>
      <span class="ellipsis grow">{app.bulk.title}…</span><span>{app.bulk.done}/{app.bulk.total}</span>
    </div>
  {/if}

  <div class="search">
    <input type="text" placeholder={t('sidebar.filterPlaceholder')} bind:value={filter} spellcheck="false" />
  </div>

  <!-- ⌘C copies the active repository / worktree name (capture: the fold arrow stops pointerdown) -->
  <div
    class="list"
    bind:this={listEl}
    class:dragging={drag?.active}
    role="presentation"
    onpointerdowncapture={(e) => setCopySource(() => active && repoName(active), e)}
  >
    {#each rows as row, i (row.kind === 'repo' ? row.path : `§${row.section.id}`)}
      {#if row.kind === 'section'}
        {@const sec = row.section}
        {@const folded = row.folded}
        <div
          class="section row"
          data-row
          class:drop-before={drag?.active && drag.to === i}
          class:drop-after={drag?.active && drag.to === rows.length && i === rows.length - 1}
          role="button"
          tabindex="0"
          onclick={() => !filter && toggleSection(sec)}
          onkeydown={(e) => {
            if (e.key !== 'Enter' && e.key !== ' ') return
            e.preventDefault()
            if (!filter) toggleSection(sec)
          }}
          oncontextmenu={(e) => sectionMenu(e, sec)}
          title={folded ? t('sidebar.showSection', { count: row.count }) : t('sidebar.hideSection')}
        >
          <span class="fold">{folded ? '▸' : '▾'}</span>
          <span class="grow ellipsis">{sec.name}</span>
          {#if folded && row.attention}<span class="dot" title={t('sidebar.sectionAttention', { count: row.attention })}>●</span>{/if}
          <span class="dim">{row.count}</span>
        </div>
      {:else}
        {@const path = row.path}
        {@const num = numbered.indexOf(path)}
        {@const s = app.summaries[path]}
        {@const wts = shownWorktrees(path)}
        {@const nWt = visibleWorktrees(path).length}
        {@const folded = app.config.collapsedRepos.includes(path)}
        <div
          class="entry"
          class:in-section={row.sectionId !== null}
          data-row
          class:drop-before={drag?.active && drag.to === i}
          class:drop-after={drag?.active && drag.to === rows.length && i === rows.length - 1}
          class:dragged={drag?.active && drag.path === path}
        >
          <button
            class="repo"
            class:active={isActive(path)}
            class:parent-active={!isActive(path) && activeEntry === path}
            onclick={() => !suppressClick && setActiveRepo(path)}
            onpointerdown={(e) => dragStart(e, path)}
            onpointermove={dragMove}
            onpointerup={dragEnd}
            onpointercancel={() => (drag = null)}
            oncontextmenu={(e) => repoMenu(e, path)}
            title={path + (num >= 0 && num < 9 ? `\n${modLabel}${num + 1}` : '') + (filter ? '' : `\n${t('sidebar.dragToReorder')}`)}
          >
            <div class="row">
              {#if nWt}
                <span
                  class="fold"
                  role="button"
                  tabindex="-1"
                  title={folded ? t('sidebar.showWorktrees', { count: nWt }) : t('sidebar.hideWorktrees')}
                  onclick={(e) => toggleCollapsed(e, path)}
                  onpointerdown={(e) => e.stopPropagation()}
                  onkeydown={() => {}}
                >
                  {folded ? '▸' : '▾'}
                </span>
              {/if}
              <span class="name grow ellipsis">{repoName(path)}</span>
              {#if folded && nWt}<span class="wt dim" title={t('sidebar.linkedWorktrees', { count: nWt })}>⧉{nWt}</span>{/if}
              {#if s?.linked}<span class="wt" title={t('sidebar.linkedWorktree')}>⧉</span>{/if}
              {#if app.bulk?.pending.includes(path)}<span class="dim" title="{app.bulk.title}…">⋯</span>{/if}
              {#if bulkError(path)}<span class="err" title={t('sidebar.fetchPullFailed', { error: bulkError(path) ?? '' })}>⚠</span>{/if}
              {#if s?.conflicts}<span class="badge conflict" title={t('sidebar.conflicts')}>!{s.conflicts}</span>
              {:else if s?.changes}<span class="badge" title={changesTitle(path)}>{changesLabel(s)}</span>{/if}
            </div>
            <div class="row sub">
              {#if s?.error}
                <span class="err ellipsis grow">⚠ {s.error}</span>
              {:else}
                <span class="branch ellipsis grow">⎇ {s?.branch ?? '…'}</span>
                {#if s?.state}<span class="state">{stateLabel(s.state)}</span>{/if}
                {#if s?.ahead}<span class="ab" title={t('sidebar.ahead')}>↑{s.ahead}</span>{/if}
                {#if s?.behind}<span class="ab" title={t('sidebar.behind')}>↓{s.behind}</span>{/if}
              {/if}
            </div>
          </button>
          {#each wts as w (w.path)}
            {@const ws_ = app.summaries[w.path]}
            <button
              class="repo wtrow"
              class:active={isActive(w.path)}
              onclick={() => setActiveRepo(w.path)}
              oncontextmenu={(e) => wtMenu(e, path, w)}
              title={w.path +
                (w.locked !== null ? `\n${w.locked ? t('sidebar.lockedReason', { reason: w.locked }) : t('sidebar.locked')}` : '')}
            >
              <div class="row">
                <span class="wt">⧉</span>
                <span class="name ellipsis grow">{repoName(w.path)}</span>
                {#if w.locked !== null}<span class="dim" title={t('sidebar.locked')}>🔒</span>{/if}
                {#if app.bulk?.pending.includes(w.path)}<span class="dim" title="{app.bulk.title}…">⋯</span>{/if}
                {#if bulkError(w.path)}<span class="err" title={t('sidebar.pullFailed', { error: bulkError(w.path) ?? '' })}>⚠</span>{/if}
                {#if ws_?.conflicts}<span class="badge conflict" title={t('sidebar.conflicts')}>!{ws_.conflicts}</span>
                {:else if ws_?.changes}<span class="badge" title={changesTitle(w.path)}>{changesLabel(ws_)}</span>{/if}
              </div>
              <div class="row sub">
                <span class="branch ellipsis grow">⎇ {headLabel(w.branch, w.head)}</span>
                {#if ws_?.state}<span class="state">{stateLabel(ws_.state)}</span>{/if}
                {#if ws_?.ahead}<span class="ab" title={t('sidebar.ahead')}>↑{ws_.ahead}</span>{/if}
                {#if ws_?.behind}<span class="ab" title={t('sidebar.behind')}>↓{ws_.behind}</span>{/if}
              </div>
            </button>
          {/each}
        </div>
      {/if}
    {/each}
    {#if !hasRepos && (filter || !ws.sections?.length)}
      <div class="hint dim">
        {#if filter}{t('sidebar.noMatch')}{:else}{t('sidebar.noRepos')}{/if}
      </div>
    {/if}
  </div>

  <div class="actions">
    <button class="add" onclick={addRepo}>{t('sidebar.addRepository')}</button>
    <button class="flat" onclick={addMenu} title={t('sidebar.moreAddOptions')}><Icon name="more" /></button>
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
  .top {
    align-items: flex-start;
  }
  .hide {
    flex: none;
    margin: 6px 6px 0 0;
    padding: 4px;
    color: var(--fg2);
    --icon-size: 16px;
  }
  .ws {
    flex: 1;
    min-width: 0;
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
  .section {
    gap: 4px;
    padding: 8px 8px 3px;
    font-size: 11px;
    font-weight: 600;
    color: var(--fg2);
    cursor: pointer;
    border-radius: 6px;
  }
  .section:hover {
    background: var(--hover);
  }
  .section .dot {
    color: var(--warn);
    font-size: 9px;
  }
  .entry.in-section {
    margin-left: 6px;
  }
  .section.drop-before,
  .entry.drop-before {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .section.drop-after,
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
  .hint {
    padding: 14px 8px;
    font-size: 12px;
  }
  .actions {
    display: flex;
    gap: 4px;
    padding: 8px;
    border-top: 1px solid var(--border);
  }
  .actions .add {
    flex: 1;
  }
</style>
