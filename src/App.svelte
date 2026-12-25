<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import type { AskpassPrompt, RepoChanged, WatchFailure } from './lib/api'
  import { localizeDeep, t } from './lib/i18n'
  import {
    app,
    initApp,
    refreshAll,
    workspace,
    setActiveRepo,
    closeTab,
    watching,
    syncWatch,
    watchFailed,
    onRepoChanged,
    openLaunches,
    startRefreshLoop,
    setCopySource,
    copySelectedName,
    toggleSidebar,
    showMenu,
    cancelOp,
    onAskpass,
    onAskpassWithdrawn,
  } from './lib/store.svelte'
  import { numberedRepos } from './lib/sections'
  import { sequencer, stashChanges } from './lib/actions'
  import { fetchAll, pull, pullDialog, pushDialog, fetchWorkspace, pullWorkspace } from './lib/syncActions'
  import { startAutoFetch } from './lib/autoFetch'
  import { reviewWorktree, finishWorktree, canFinish } from './lib/worktreeActions'
  import { splitter, mod, isCopyKey, modLabel, revLabel, headLabel } from './lib/ui'
  import { repoName, splitPath } from './lib/paths'
  import { stateText } from './lib/stateLabels'
  import { requestCommitBoxFocus } from './lib/focus.svelte'
  import { resizable } from './lib/resizable.svelte'
  import { newest } from './lib/newest'
  import Icon from './components/Icon.svelte'
  import Caret from './components/Caret.svelte'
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

  // it leaves the toolbar its least
  const side = resizable('sidebar', 240, 170, 480, { leave: 600 })

  const st = $derived(app.status)
  const conflictCount = $derived(st?.files.filter((f) => f.conflict).length ?? 0)
  const changeCount = $derived(st?.files.length ?? 0)
  const current = $derived(app.branches.find((b) => b.kind === 'local' && b.current))
  const linked = $derived(!!app.config.activeRepo && !!app.summaries[app.config.activeRepo]?.linked)
  const showFinish = $derived(
    canFinish(
      linked,
      current?.name,
      app.branches.find((b) => b.base),
    ),
  )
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
    const stopRefreshLoop = startRefreshLoop()
    const stopAutoFetch = startAutoFetch()
    const off = [
      listen<RepoChanged>('repo-changed', ({ payload: e }) => onRepoChanged(e.path, e.refs, e.files)),
      listen<WatchFailure>('watch-failed', ({ payload: f }) => watchFailed([localizeDeep(f)])),
      listen('cli-open', () => openLaunches()),
      listen<AskpassPrompt>('askpass', ({ payload }) => onAskpass(payload)),
      listen<number>('askpass-withdrawn', ({ payload }) => onAskpassWithdrawn(payload)),
    ]
    return () => {
      stopRefreshLoop()
      stopAutoFetch()
      for (const u of off) u.then((f) => f())
    }
  })

  let toolbar = $state<HTMLElement>()
  let toolbarW = $state(0)
  /**
   * How much the toolbar leaves out for want of room. 1: Fetch, Pull and Push show their icons only, and
   * Review, Finish, Stash and Stashes go to a ⋯ menu; 2: so do Fetch, Pull, Push and Refresh.
   */
  let compact = $state(0)
  /** whatever changes the least room the toolbar needs, but for `compact` */
  const needs = $derived(
    [showFinish, shown, !!app.annotate, !!app.compare, !!app.overview, changeCount, st?.ahead, st?.behind, t('app.fetch')].join(),
  )
  /** the least room each level that didn't fit needs, for the `needs` it was measured with */
  let measured: { needs: string; least: number[] } = { needs: '', least: [] }
  const fitted = newest()
  // leaves out as little as fits, tried from the fullest before the browser paints
  $effect(() => {
    const el = toolbar
    const w = toolbarW
    if (measured.needs !== needs) measured = { needs, least: [] }
    const { least } = measured
    if (!el || !w) return
    const isNewest = fitted.begin()
    void (async () => {
      // under 900 px the names have more use of the room than the words
      for (let level = w < 900 ? 1 : 0; level <= 2; level++) {
        if (level < 2 && least[level] > w) continue
        compact = level
        await tick()
        if (!isNewest() || el.scrollWidth <= el.clientWidth) return
        least[level] = el.scrollWidth
      }
    })()
  })
  /** the toolbar's actions that have no room in a narrow window */
  function moreMenu(e: MouseEvent) {
    const r = app.config.activeRepo!
    showMenu(e, [
      { label: t('app.review'), action: () => reviewWorktree(r) },
      ...(showFinish ? [{ label: t('app.finish'), disabled: !!app.busy, action: () => finishWorktree(r) }] : []),
      '-',
      ...(compact === 2
        ? ([
            { label: t('app.fetch'), disabled: !!app.busy, action: () => fetchAll() },
            { label: t('app.pull'), shortcut: `${modLabel}T`, disabled: !!app.busy, action: () => pull() },
            { label: t('app.pullOptions'), disabled: !!app.busy, action: () => pullDialog() },
            { label: t('app.push'), shortcut: `${modLabel}Shift+K`, disabled: !!app.busy, action: () => pushDialog() },
            { label: t('common.refresh'), shortcut: 'F5', action: () => refreshAll(true) },
            '-',
          ] as const)
        : []),
      { label: t('app.stash'), disabled: !!app.busy, action: () => stashChanges() },
      { label: t('app.stashes'), action: () => (app.stashOpen = true) },
    ])
  }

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
      if (app.config.activeRepo) requestCommitBoxFocus()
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
      <header class="toolbar row" class:narrow={compact > 0} bind:this={toolbar} bind:clientWidth={toolbarW}>
        <button
          class="branch-btn"
          onclick={() => (app.worktreesOpen = true)}
          title={`${app.config.activeRepo}\n${t('app.worktreesTitle')}`}
        >
          <span class="ellipsis"><Icon name="worktree" inline /> {repoName(app.config.activeRepo)}</span>
          <Caret />
        </button>
        <button
          class="branch-btn"
          onclick={() => (app.branchesOpen = !app.branchesOpen)}
          title={t('app.branchesTitle', { shortcut: `${modLabel}B` })}
        >
          <span class="mono"><Icon name="branch" inline /> {headLabel(st?.branch, st?.head)}</span>
          {#if st?.ahead}<span class="ab">↑{st.ahead}</span>{/if}
          {#if st?.behind}<span class="ab">↓{st.behind}</span>{/if}
          <Caret />
        </button>

        <div class="tabs">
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

        {#if !compact}
          <button class="flat" onclick={() => app.config.activeRepo && reviewWorktree(app.config.activeRepo)} title={t('app.reviewTitle')}>
            {t('app.review')}
          </button>
          {#if showFinish}
            <button
              class="flat"
              disabled={!!app.busy}
              onclick={() => app.config.activeRepo && finishWorktree(app.config.activeRepo)}
              title={t(linked ? 'app.finishTitle' : 'app.finishBranchTitle')}
            >
              {t('app.finish')}
            </button>
          {/if}
        {/if}
        {#if compact < 2}
          <span class="vsep"></span>
          <button class="flat" disabled={!!app.busy} onclick={fetchAll} title={t('app.fetchTitle')}>
            <Icon name="fetch" inline={!compact} />{compact ? '' : ` ${t('app.fetch')}`}
          </button>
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
            <Icon name="pull" inline={!compact} />{compact ? '' : ` ${t('app.pull')}`}
          </button>
          <button
            class="flat"
            disabled={!!app.busy}
            onclick={() => pushDialog()}
            title={t('app.pushTitle', { shortcut: `${modLabel}Shift+K` })}
          >
            <Icon name="push" inline={!compact} />{compact ? '' : ` ${t('app.push')}`}
          </button>
        {/if}
        <span class="vsep"></span>
        <!-- only hidden: measuring tries the fuller levels first, and a new button would lose the focus or a click -->
        <button class="flat" style:display={compact ? null : 'none'} onclick={moreMenu} title={t('panels.more')}>
          <Icon name="more" />
        </button>
        {#if !compact}
          <button class="flat" disabled={!!app.busy} onclick={stashChanges} title={t('app.stashTitle')}>{t('app.stash')}</button>
          <button class="flat" onclick={() => (app.stashOpen = true)} title={t('app.stashesTitle')}>{t('app.stashes')}</button>
          <span class="vsep"></span>
        {/if}
        {#if compact < 2}
          <button class="flat" onclick={() => refreshAll(true)} title={t('app.refreshTitle')}><Icon name="refresh" /></button>
        {/if}
        <button class="flat" onclick={() => (app.settingsOpen = true)} title={t('app.settings')}><Icon name="settings" /></button>
      </header>

      {#if st?.state.kind}
        <div class="banner row">
          <b>{stateText(st.state.kind, 'banner')}</b>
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
      {#if app.busy}<span class="spin"><Icon name="spinner" inline /></span><span>{app.busy}…</span>{@render cancelButton(
          app.busyCancel,
          app.busy,
        )}{:else if !app.bulk}<span class="dim">{t('app.ready')}</span>{/if}
      {#if app.bulk}<span class="spin"><Icon name="spinner" inline /></span><span>
          {app.bulk.title}… {app.bulk.done}/{app.bulk.total}
        </span>{@render cancelButton(app.bulk.run, app.bulk.title)}{/if}
      <span class="grow"></span>
      {#if current?.upstream}<span class="dim ellipsis">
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
  .toolbar > * {
    flex-shrink: 0;
  }
  /* its buttons shrink one by one, with the toolbar's */
  .tabs {
    display: contents;
  }
  .toolbar > .branch-btn {
    /* the branch's name gives way before the worktree's */
    flex-shrink: 1;
    min-width: 60px;
  }
  .toolbar > .branch-btn ~ .branch-btn {
    flex-shrink: 6;
    min-width: 96px; /* with ↑n ↓n beside the name */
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
  .tabs button {
    flex: none;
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
  .narrow .tabs button {
    padding: 0 8px;
  }
  .tabs button.on {
    border-bottom-color: var(--accent);
    font-weight: 600;
  }
  .tabs button:hover {
    background: var(--hover);
  }
  .tabs button:first-child {
    margin-left: 10px;
  }
  .tabs .ann {
    flex: 0 6 auto;
    min-width: 60px;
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
  .welcome h2 {
    margin: 0 0 8px;
    font-weight: 600;
  }
  .small {
    font-size: 12px;
  }
</style>
