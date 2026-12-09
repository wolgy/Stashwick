<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import type { RepoChanged, WatchFailure } from './lib/api'
  import {
    app, initApp, refreshAll, refreshStatus, refreshSummaries, repoName, workspace, setActiveRepo, mod, modLabel, short, closeAnnotate,
    closeCompare, revLabel, closeOverview, watching, watchPaths, syncWatch, watchFailed, onRepoChanged, refreshActive,
    refreshPolled, polled, openLaunches,
  } from './lib/store.svelte'
  import { fetchAll, pull, pullDialog, pushDialog, sequencer, stashChanges, fetchWorkspace, pullWorkspace, reviewWorktree, finishWorktree } from './lib/actions'
  import { splitter, sizeStore } from './lib/ui'
  import Sidebar from './components/Sidebar.svelte'
  import CommitView from './components/CommitView.svelte'
  import LogView from './components/LogView.svelte'
  import AnnotateView from './components/AnnotateView.svelte'
  import CompareView from './components/CompareView.svelte'
  import BranchesPopup from './components/BranchesPopup.svelte'
  import MergeTool from './components/MergeTool.svelte'
  import Panels from './components/Panels.svelte'
  import Overlays from './components/Overlays.svelte'
  import InteractiveRebase from './components/InteractiveRebase.svelte'
  import WorkspaceOverview from './components/WorkspaceOverview.svelte'

  const sideW = sizeStore('sidebar', 240)
  let side = $state(sideW.get())
  let s0 = 0

  const st = $derived(app.status)
  const conflictCount = $derived(st?.files.filter((f) => f.conflict).length ?? 0)
  const changeCount = $derived(st?.files.length ?? 0)
  const current = $derived(app.branches.find((b) => b.kind === 'local' && b.current))

  // Watch the workspace's repositories and worktrees for changes (Settings → Watch files for
  // changes); synced again whenever that set changes. Off: watch nothing and poll as before.
  const watchKey = $derived(watching() ? watchPaths().join('\n') : '')
  $effect(() => {
    const k = watchKey
    if (app.ready) untrack(() => syncWatch(k ? k.split('\n') : []))
  })
  onMount(() => {
    // then the repositories asked for on the command line (`stashwick .`)
    initApp().then(openLaunches)
    const isPolled = (p: string | null) => !!p && polled.has(p)
    // watched, the active repository's status only, a cheap check for anything the watcher missed;
    // otherwise everything, edited files included (nothing else reports those)
    const onFocus = () => (!watching() ? refreshAll(true) : isPolled(app.config.activeRepo) ? refreshActive(true, true) : refreshStatus())
    window.addEventListener('focus', onFocus)
    const off = [
      listen<RepoChanged>('repo-changed', ({ payload: e }) => onRepoChanged(e.path, e.refs)),
      listen<WatchFailure>('watch-failed', ({ payload: f }) => watchFailed([f])),
      listen('cli-open', () => openLaunches()),
    ]
    // Watching: the active repository's status on focus, everything every 90 s as a safety net, and
    // repositories that can't be watched like below. Not watching: the open repository every 4 s
    // while focused, all summaries every 30 s.
    const t1 = setInterval(() => {
      if (document.hasFocus() && !app.busy && (!watching() || isPolled(app.config.activeRepo))) refreshStatus()
    }, 4000)
    const t2 = setInterval(() => {
      if (app.busy) return
      if (watching()) refreshPolled()
      else refreshSummaries()
    }, 30000)
    const t3 = setInterval(() => watching() && !app.busy && refreshSummaries(), 90000)
    return () => {
      window.removeEventListener('focus', onFocus)
      for (const u of off) u.then((f) => f())
      clearInterval(t1)
      clearInterval(t2)
      clearInterval(t3)
    }
  })

  function onKey(e: KeyboardEvent) {
    if (app.dialog || app.mergeFile || app.rebase) return
    const k = e.key.toLowerCase()
    if (e.key === 'F5' || (mod(e) && k === 'r')) {
      e.preventDefault()
      refreshAll(true)
    } else if (mod(e) && e.shiftKey && k === 'k') {
      e.preventDefault()
      pushDialog()
    } else if (mod(e) && k === 'k') {
      e.preventDefault()
      app.view = 'commit'
      setTimeout(() => document.querySelector<HTMLTextAreaElement>('.commitbox textarea')?.focus())
    } else if (mod(e) && e.shiftKey && k === 't') {
      e.preventDefault()
      pullWorkspace()
    } else if (mod(e) && e.shiftKey && k === 'f') {
      e.preventDefault()
      fetchWorkspace()
    } else if (mod(e) && k === 't') {
      e.preventDefault()
      pull()
    } else if (mod(e) && k === 'b') {
      e.preventDefault()
      app.branchesOpen = !app.branchesOpen
    } else if (mod(e) && k === 'l') {
      e.preventDefault()
      app.view = 'log'
    } else if (mod(e) && /^[1-9]$/.test(e.key)) {
      const r = workspace().repos[Number(e.key) - 1]
      if (r) {
        e.preventDefault()
        setActiveRepo(r)
      }
    }
  }

  const stateLabel: Record<string, string> = {
    merging: 'Merge in progress',
    rebasing: 'Rebase in progress',
    'cherry-picking': 'Cherry-pick in progress',
    reverting: 'Revert in progress',
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="app">
  <div class="sidebar-wrap" style="width:{side}px">
    <Sidebar />
  </div>
  <div class="splitter" use:splitter={{ onStart: () => (s0 = side), onDelta: (dx) => { side = Math.max(170, Math.min(480, s0 + dx)); sideW.set(side) } }}></div>

  <div class="main">
    {#if !app.config.activeRepo}
      <div class="empty welcome">
        <div>
          <h2>Stashwick</h2>
          <p class="muted">Add, clone or init a repository with the buttons on the left to get started.<br />Workspaces group related repositories; switch with the selector at the top-left.</p>
          <p class="dim small">
            {modLabel}K commit · {modLabel}Shift+K push · {modLabel}T pull · {modLabel}Shift+F / {modLabel}Shift+T fetch / pull all · {modLabel}B branches · {modLabel}L log · {modLabel}1–9 switch repo · F5 refresh
          </p>
        </div>
      </div>
    {:else}
      <header class="toolbar row">
        <span class="repo-name ellipsis" title={app.config.activeRepo}>{repoName(app.config.activeRepo)}</span>
        <button class="branch-btn" onclick={() => (app.worktreesOpen = true)} title="Worktrees: list, add, open and remove">
          <span class="ellipsis">⧉ {repoName(app.config.activeRepo)}</span>
          <span class="dim">▾</span>
        </button>
        <button class="branch-btn" onclick={() => (app.branchesOpen = !app.branchesOpen)} title="Branches ({modLabel}B)">
          <span class="mono">⎇ {st?.branch ?? (st?.head ? `(${short(st.head)})` : '…')}</span>
          {#if st?.ahead}<span class="ab">↑{st.ahead}</span>{/if}
          {#if st?.behind}<span class="ab">↓{st.behind}</span>{/if}
          <span class="dim">▾</span>
        </button>

        <div class="tabs row">
          <button class:on={app.view === 'commit'} onclick={() => (app.view = 'commit')} title="{modLabel}K">
            Commit {#if changeCount}<span class="badge">{changeCount}</span>{/if}
          </button>
          <button class:on={app.view === 'log'} onclick={() => (app.view = 'log')} title="{modLabel}L">Log</button>
          {#if app.annotate}
            <button class="ann" class:on={app.view === 'annotate'} onclick={() => (app.view = 'annotate')} title="Annotate {app.annotate.path}">
              <span class="ellipsis">Annotate: {app.annotate.path.split('/').pop()}</span>
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span class="x" title="Close" onclick={(e) => { e.stopPropagation(); closeAnnotate() }}>×</span>
            </button>
          {/if}
          {#if app.compare}
            {@const cmp = `${revLabel(app.compare.a)} ↔ ${revLabel(app.compare.b)}`}
            <button class="ann" class:on={app.view === 'compare'} onclick={() => (app.view = 'compare')} title="Compare {cmp}">
              <span class="ellipsis">Compare: {cmp}</span>
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span class="x" title="Close" onclick={(e) => { e.stopPropagation(); closeCompare() }}>×</span>
            </button>
          {/if}
          {#if app.overview}
            <button class="ann" class:on={app.view === 'overview'} onclick={() => (app.view = 'overview')} title="Workspace overview: every repository and worktree">
              <span class="ellipsis">Overview</span>
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span class="x" title="Close" onclick={(e) => { e.stopPropagation(); closeOverview() }}>×</span>
            </button>
          {/if}
        </div>

        <span class="grow"></span>

        <button class="flat" onclick={() => app.config.activeRepo && reviewWorktree(app.config.activeRepo)} title="Review Changes: this checkout against its base branch since the merge base, uncommitted and untracked files included">Review</button>
        {#if app.config.activeRepo && app.summaries[app.config.activeRepo]?.linked}
          <button class="flat" disabled={!!app.busy} onclick={() => app.config.activeRepo && finishWorktree(app.config.activeRepo)} title="Finish Worktree: merge, squash or rebase this worktree's branch into the base branch, then remove the worktree and delete the branch">Finish…</button>
        {/if}
        <span class="vsep"></span>
        <button class="flat" disabled={!!app.busy} onclick={fetchAll} title="Fetch all remotes">⇣ Fetch</button>
        <button class="flat" disabled={!!app.busy} onclick={pull} oncontextmenu={(e) => { e.preventDefault(); pullDialog() }} title="Pull ({modLabel}T) — right-click for options">⤓ Pull</button>
        <button class="flat" disabled={!!app.busy} onclick={() => pushDialog()} title="Push ({modLabel}Shift+K)">⤒ Push</button>
        <span class="vsep"></span>
        <button class="flat" disabled={!!app.busy} onclick={stashChanges} title="Stash changes">Stash</button>
        <button class="flat" onclick={() => (app.stashOpen = true)} title="Stash list">Stashes…</button>
        <span class="vsep"></span>
        <button class="flat" onclick={() => refreshAll(true)} title="Refresh (F5)">⟳</button>
        <button class="flat" onclick={() => (app.settingsOpen = true)} title="Settings">⚙</button>
      </header>

      {#if st?.state.kind}
        <div class="banner row">
          <b>{stateLabel[st.state.kind]}</b>
          <span class="muted ellipsis grow">{st.state.detail ?? ''}</span>
          {#if conflictCount}
            <span class="conf">{conflictCount} conflicted file{conflictCount > 1 ? 's' : ''}</span>
            <button class="primary" onclick={() => (app.mergeFile = st.files.find((f) => f.conflict)!.path)}>Resolve Conflicts…</button>
          {:else}
            <button class="primary" disabled={!!app.busy} onclick={() => sequencer('continue')}>Continue</button>
          {/if}
          {#if st.state.kind === 'rebasing' || st.state.kind === 'cherry-picking'}
            <button disabled={!!app.busy} onclick={() => sequencer('skip')}>Skip</button>
          {/if}
          <button disabled={!!app.busy} onclick={() => sequencer('abort')}>Abort</button>
        </div>
      {/if}

      <div class="content">
        {#if app.view === 'commit'}
          <CommitView />
        {:else if app.view === 'annotate' && app.annotate}
          <AnnotateView />
        {:else if app.view === 'compare' && app.compare}
          <CompareView />
        {:else if app.view === 'overview' && app.overview}
          <WorkspaceOverview />
        {:else}
          <LogView />
        {/if}
      </div>
    {/if}

    <footer class="statusbar row">
      {#if app.busy}<span class="spin">◐</span><span>{app.busy}…</span>{:else if !app.bulk}<span class="dim">Ready</span>{/if}
      {#if app.bulk}<span class="spin">◐</span><span>{app.bulk.title}… {app.bulk.done}/{app.bulk.total}</span>{/if}
      <span class="grow"></span>
      {#if current?.upstream}<span class="dim">tracking {current.upstream}{current.gone ? ' (gone)' : ''}</span>{/if}
      <button class="flat sb" onclick={() => (app.consoleOpen = !app.consoleOpen)}>Console{app.console.some((c) => !c.ok) ? ' •' : ''}</button>
    </footer>
  </div>
</div>

<BranchesPopup />
<MergeTool />
<Panels />
<InteractiveRebase />
<Overlays />

<style>
  .app {
    display: flex;
    height: 100%;
  }
  .sidebar-wrap {
    flex: none;
    min-width: 0;
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .toolbar {
    height: 40px;
    flex: none;
    padding: 0 8px;
    gap: 4px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  .repo-name {
    font-weight: 600;
    font-size: 14px;
    max-width: 220px;
    padding: 0 6px;
  }
  .branch-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border-color: transparent;
    max-width: 320px;
  }
  .branch-btn:hover {
    background: var(--hover);
  }
  .branch-btn .mono {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ab {
    font-size: 11px;
    color: var(--accent);
  }
  .tabs {
    margin-left: 14px;
    gap: 0;
  }
  .tabs button {
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    border-radius: 0;
    height: 40px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .tabs button.on {
    border-bottom-color: var(--accent);
    font-weight: 600;
  }
  .tabs button:hover {
    background: var(--hover);
  }
  .tabs .ann {
    max-width: 260px;
  }
  .tabs .x {
    color: var(--fg3);
    padding: 0 3px;
    border-radius: 3px;
  }
  .tabs .x:hover {
    color: var(--fg);
    background: var(--border2);
  }
  .vsep {
    width: 1px;
    height: 18px;
    background: var(--border2);
    margin: 0 4px;
  }
  .banner {
    padding: 6px 12px;
    background: var(--conf-bg);
    border-bottom: 1px solid var(--warn);
    gap: 8px;
    flex: none;
  }
  .conf {
    color: var(--danger);
    font-weight: 600;
  }
  .content {
    flex: 1;
    min-height: 0;
  }
  .statusbar {
    height: 24px;
    flex: none;
    padding: 0 8px;
    font-size: 12px;
    border-top: 1px solid var(--border);
    background: var(--panel);
    gap: 6px;
  }
  .sb {
    font-size: 12px;
    padding: 0 6px;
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
  .welcome h2 {
    margin: 0 0 8px;
    font-weight: 600;
  }
  .small {
    font-size: 12px;
  }
</style>
