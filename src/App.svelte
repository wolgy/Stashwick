<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import type { AskpassPrompt, RepoChanged, WatchFailure } from './lib/api'
  import { localizeDeep, t } from './lib/i18n'
  import {
    app,
    initApp,
    refreshAll,
    refreshStatus,
    refreshSummaries,
    workspace,
    setActiveRepo,
    closeTab,
    watching,
    syncWatch,
    watchFailed,
    onRepoChanged,
    refreshActive,
    refreshPolled,
    polled,
    openLaunches,
    refreshStaleSummaries,
    setCopySource,
    copySelectedName,
    toggleSidebar,
    cancelOp,
    onAskpass,
    onAskpassWithdrawn,
  } from './lib/store.svelte'
  import { numberedRepos } from './lib/sections'
  import {
    fetchAll,
    pull,
    pullDialog,
    pushDialog,
    sequencer,
    stashChanges,
    fetchWorkspace,
    pullWorkspace,
    reviewWorktree,
    finishWorktree,
  } from './lib/actions'
  import { splitter, mod, isCopyKey, modLabel, revLabel, headLabel } from './lib/ui'
  import { repoName, splitPath } from './lib/paths'
  import { resizable } from './lib/resizable.svelte'
  import Icon from './components/Icon.svelte'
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

  const side = resizable('sidebar', 240, 170, 480)

  const st = $derived(app.status)
  const conflictCount = $derived(st?.files.filter((f) => f.conflict).length ?? 0)
  const changeCount = $derived(st?.files.length ?? 0)
  const current = $derived(app.branches.find((b) => b.kind === 'local' && b.current))
  const inProgress = (k: string) =>
    ({
      merging: t('app.mergeInProgress'),
      rebasing: t('app.rebaseInProgress'),
      'cherry-picking': t('app.cherryPickInProgress'),
      reverting: t('app.revertInProgress'),
    })[k] ?? k
  // the tab shown: a closed Annotate, Compare or Overview tab shows the Log
  const shown = $derived(
    (app.view === 'annotate' && !app.annotate) || (app.view === 'compare' && !app.compare) || (app.view === 'overview' && !app.overview)
      ? 'log'
      : app.view,
  )

  // Watch the active repository for changes (Settings → Watch files for changes); synced again
  // when another one is selected. Off: watch nothing and poll as before.
  const watchKey = $derived(watching() ? (app.config.activeRepo ?? '') : '')
  $effect(() => {
    const k = watchKey
    if (app.ready) untrack(() => syncWatch(k ? [k] : []))
  })
  onMount(() => {
    // then the repositories asked for on the command line (`stashwick .`)
    initApp().then(openLaunches)
    const isPolled = (p: string | null) => !!p && polled.has(p)
    // watched: the active repository's status, a cheap check for anything the watcher missed, and
    // the other sidebar rows (not watched) unless they were loaded in the last 30 s; otherwise
    // everything, edited files included (nothing else reports those)
    const onFocus = () => {
      if (!watching()) return void refreshAll(true)
      if (isPolled(app.config.activeRepo)) refreshActive(true, true)
      else refreshStatus()
      refreshStaleSummaries(30000)
    }
    window.addEventListener('focus', onFocus)
    const off = [
      listen<RepoChanged>('repo-changed', ({ payload: e }) => onRepoChanged(e.path, e.refs, e.files)),
      listen<WatchFailure>('watch-failed', ({ payload: f }) => watchFailed([localizeDeep(f)])),
      listen('cli-open', () => openLaunches()),
      listen<AskpassPrompt>('askpass', ({ payload }) => onAskpass(payload)),
      listen<number>('askpass-withdrawn', ({ payload }) => onAskpassWithdrawn(payload)),
    ]
    // Watching: the active repository's status on focus, the other sidebar rows on focus and every
    // 90 s while focused, and a repository that can't be watched like below. Not watching: the open
    // repository every 4 s while focused, all summaries every 30 s while focused. Nothing runs in the
    // background but the watcher.
    const t1 = setInterval(() => {
      if (document.hasFocus() && !app.busy && (!watching() || isPolled(app.config.activeRepo))) refreshStatus()
    }, 4000)
    const t2 = setInterval(() => {
      if (app.busy || !document.hasFocus()) return
      if (watching()) refreshPolled()
      else refreshSummaries()
    }, 30000)
    const t3 = setInterval(() => watching() && !app.busy && document.hasFocus() && refreshSummaries(), 90000)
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
    if (isCopyKey(e) && !e.defaultPrevented) {
      if (copySelectedName()) e.preventDefault()
      return
    }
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
    } else if (mod(e) && !e.altKey && (e.key === '\\' || e.code === 'Backslash')) {
      // Not with Alt: on Windows AltGr counts as Ctrl+Alt, and layouts such as German type \ with it
      // (AltGr+ß), so typing a backslash would toggle the sidebar. Those layouts get the physical key
      // at the US \ position instead (# on a German keyboard).
      e.preventDefault()
      toggleSidebar()
    } else if (mod(e) && k === 'l') {
      e.preventDefault()
      app.view = 'log'
    } else if (mod(e) && /^[1-9]$/.test(e.key)) {
      // as numbered in the sidebar: folded sections are left out
      const r = numberedRepos(workspace())[Number(e.key) - 1]
      if (r) {
        e.preventDefault()
        setActiveRepo(r)
      }
    }
  }
</script>

<svelte:window onkeydown={onKey} onpointerdowncapture={(e) => setCopySource(null, e)} />

<div class="app">
  <!-- hidden, the sidebar stays mounted: its filter text and scroll position are there when it comes back -->
  <div class="sidebar-wrap" style="width:{side.size}px" style:display={app.config.sidebarHidden ? 'none' : null}>
    <Sidebar />
  </div>
  {#if app.config.sidebarHidden}
    <!-- a thin strip keeps a way back besides the shortcut -->
    <div class="sidebar-strip">
      <button class="flat" onclick={toggleSidebar} title={t('app.showSidebar', { shortcut: `${modLabel}\\` })}>
        <Icon name="sidebar" />
      </button>
    </div>
  {:else}
    <div class="splitter" use:splitter={side.drag}></div>
  {/if}

  <div class="main">
    {#if !app.config.activeRepo}
      <div class="empty welcome">
        <div>
          <h2>Stashwick</h2>
          <p class="muted">{t('app.welcome')}<br />{t('app.welcomeWorkspaces')}</p>
          <p class="dim small">
            {t('app.shortcutsHint', { mod: modLabel })}
          </p>
        </div>
      </div>
    {:else}
      <header class="toolbar row">
        <span class="repo-name ellipsis" title={app.config.activeRepo}>{repoName(app.config.activeRepo)}</span>
        <button class="branch-btn" onclick={() => (app.worktreesOpen = true)} title={t('app.worktreesTitle')}>
          <span class="ellipsis">⧉ {repoName(app.config.activeRepo)}</span>
          <span class="dim">▾</span>
        </button>
        <button
          class="branch-btn"
          onclick={() => (app.branchesOpen = !app.branchesOpen)}
          title={t('app.branchesTitle', { shortcut: `${modLabel}B` })}
        >
          <span class="mono">⎇ {headLabel(st?.branch, st?.head)}</span>
          {#if st?.ahead}<span class="ab">↑{st.ahead}</span>{/if}
          {#if st?.behind}<span class="ab">↓{st.behind}</span>{/if}
          <span class="dim">▾</span>
        </button>

        <div class="tabs row">
          <button class:on={app.view === 'commit'} onclick={() => (app.view = 'commit')} title="{modLabel}K">
            {t('app.commitTab')}
            {#if changeCount}<span class="badge">{changeCount}</span>{/if}
          </button>
          <button class:on={app.view === 'log'} onclick={() => (app.view = 'log')} title="{modLabel}L">{t('app.logTab')}</button>
          {#snippet tab(view: 'annotate' | 'compare' | 'overview', label: string, title: string)}
            <!-- Middle click closes the tab, as in most tabbed apps. It arrives as `auxclick`, or as
                 `click` in WebKit before Safari 18.2 (macOS 14 and older), which has no `auxclick`.
                 The press's default is prevented so Linux doesn't paste the primary selection or
                 start autoscroll. -->
            {@const clicked = (e: MouseEvent) => {
              if (e.button === 1) closeTab(view)
              else if (e.button === 0) app.view = view
            }}
            <button
              class="ann"
              class:on={app.view === view}
              onclick={clicked}
              onauxclick={clicked}
              {title}
              onmousedown={(e) => {
                if (e.button === 1) e.preventDefault()
              }}
            >
              <span class="ellipsis">{label}</span>
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span
                class="x"
                title={t('common.close')}
                onclick={(e) => {
                  e.stopPropagation()
                  closeTab(view)
                }}
              >
                <Icon name="close" />
              </span>
            </button>
          {/snippet}
          {#if app.annotate}{@render tab(
              'annotate',
              t('app.annotateTab', { name: splitPath(app.annotate.path).name }),
              t('app.annotateTabTitle', { path: app.annotate.path }),
            )}{/if}
          {#if app.compare}
            {@const sides = { a: revLabel(app.compare.a), b: revLabel(app.compare.b) }}
            {@render tab('compare', t('app.compareTab', sides), t('app.compareTabTitle', sides))}
          {/if}
          {#if app.overview}{@render tab('overview', t('app.overviewTab'), t('app.overviewTabTitle'))}{/if}
        </div>

        <span class="grow"></span>

        <button class="flat" onclick={() => app.config.activeRepo && reviewWorktree(app.config.activeRepo)} title={t('app.reviewTitle')}>
          {t('app.review')}
        </button>
        {#if app.config.activeRepo && app.summaries[app.config.activeRepo]?.linked}
          <button
            class="flat"
            disabled={!!app.busy}
            onclick={() => app.config.activeRepo && finishWorktree(app.config.activeRepo)}
            title={t('app.finishTitle')}
          >
            {t('app.finish')}
          </button>
        {/if}
        <span class="vsep"></span>
        <button class="flat" disabled={!!app.busy} onclick={fetchAll} title={t('app.fetchTitle')}>⇣ {t('app.fetch')}</button>
        <button
          class="flat"
          disabled={!!app.busy}
          onclick={pull}
          oncontextmenu={(e) => {
            e.preventDefault()
            pullDialog()
          }}
          title={t('app.pullTitle', { shortcut: `${modLabel}T` })}
        >
          ⤓ {t('app.pull')}
        </button>
        <button
          class="flat"
          disabled={!!app.busy}
          onclick={() => pushDialog()}
          title={t('app.pushTitle', { shortcut: `${modLabel}Shift+K` })}
        >
          ⤒ {t('app.push')}
        </button>
        <span class="vsep"></span>
        <button class="flat" disabled={!!app.busy} onclick={stashChanges} title={t('app.stashTitle')}>{t('app.stash')}</button>
        <button class="flat" onclick={() => (app.stashOpen = true)} title={t('app.stashesTitle')}>{t('app.stashes')}</button>
        <span class="vsep"></span>
        <button class="flat" onclick={() => refreshAll(true)} title={t('app.refreshTitle')}><Icon name="refresh" /></button>
        <button class="flat" onclick={() => (app.settingsOpen = true)} title={t('app.settings')}><Icon name="settings" /></button>
      </header>

      {#if st?.state.kind}
        <div class="banner row">
          <b>{inProgress(st.state.kind)}</b>
          <span class="muted ellipsis grow">{st.state.detail ?? ''}</span>
          {#if conflictCount}
            <span class="conf">{t('app.conflictedFiles', { count: conflictCount })}</span>
            <button class="primary" onclick={() => (app.mergeFile = st.files.find((f) => f.conflict)!.path)}>
              {t('app.resolveConflicts')}
            </button>
          {:else}
            <button class="primary" disabled={!!app.busy} onclick={() => sequencer('continue')}>{t('common.continue')}</button>
          {/if}
          {#if st.state.kind === 'rebasing' || st.state.kind === 'cherry-picking'}
            <button disabled={!!app.busy} onclick={() => sequencer('skip')}>{t('common.skip')}</button>
          {/if}
          <button disabled={!!app.busy} onclick={() => sequencer('abort')}>{t('common.abort')}</button>
        </div>
      {/if}

      <div class="content">
        {#if shown === 'commit'}
          <CommitView />
        {:else if shown === 'annotate'}
          <AnnotateView />
        {:else if shown === 'compare'}
          <CompareView />
        {:else if shown === 'overview'}
          <WorkspaceOverview />
        {/if}
        <!-- kept mounted while another tab is shown: coming back keeps its commits, selection and scroll position -->
        <div class="pane" hidden={shown !== 'log'}>
          <LogView active={shown === 'log'} />
        </div>
      </div>
    {/if}

    <!-- stops a running fetch, push, Fetch All or Pull All (null id: the operation can't be stopped) -->
    {#snippet cancelButton(id: number | null, title: string)}
      {#if id !== null}
        <button
          class="flat sb"
          disabled={app.cancelling.includes(id)}
          onclick={() => cancelOp(id)}
          title={t('app.cancelOpTitle', { title })}
        >
          {t('common.cancel')}
        </button>
      {/if}
    {/snippet}
    <footer class="statusbar row">
      {#if app.busy}<span class="spin">◐</span><span>{app.busy}…</span>{@render cancelButton(
          app.busyCancel,
          app.busy,
        )}{:else if !app.bulk}<span class="dim">{t('app.ready')}</span>{/if}
      {#if app.bulk}<span class="spin">◐</span><span>{app.bulk.title}… {app.bulk.done}/{app.bulk.total}</span>{@render cancelButton(
          app.bulk.run,
          app.bulk.title,
        )}{/if}
      <span class="grow"></span>
      {#if current?.upstream}<span class="dim">
          {t(current.gone ? 'app.trackingGone' : 'app.tracking', { upstream: current.upstream })}
        </span>{/if}
      <button class="flat sb" onclick={() => (app.consoleOpen = !app.consoleOpen)}>
        {t('app.console')}{app.console.some((c) => !c.ok) ? ' •' : ''}
      </button>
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
  .sidebar-strip {
    flex: none;
    width: 28px;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: 8px;
    background: var(--panel);
    border-right: 1px solid var(--border);
  }
  .sidebar-strip button {
    padding: 4px;
    color: var(--fg2);
    --icon-size: 16px;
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
    display: inline-flex;
    --icon-size: 12px;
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
  .pane {
    height: 100%;
  }
  .pane[hidden] {
    display: none;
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
