<script lang="ts">
  import { api, type Worktree } from '../lib/api'
  import { app, repo, showMenu, openWorktree, openInEditor } from '../lib/store.svelte'
  import { newWorktree, removeWorktree, lockWorktree, moveWorktree, pruneWorktrees, worktreeMenuItems } from '../lib/actions'
  import { repoName, short } from '../lib/ui'
  import Panel from './Panel.svelte'

  let worktrees = $state<Worktree[]>([])
  let wtError = $state('')
  /** what the sidebar knows of the worktrees (main checkout's branch, its linked worktrees): reload when it changes */
  const wtKey = $derived.by(() => {
    const r = repo()
    const s = r ? app.summaries[app.summaries[r]?.main ?? r] : undefined
    return JSON.stringify([s?.branch, s?.worktrees])
  })
  $effect(() => {
    if (repo()) {
      app.refsToken
      wtKey
      api.worktreeList(repo()!)
        .then((w) => ((worktrees = w), (wtError = '')))
        .catch((e) => ((worktrees = []), (wtError = String(e))))
    }
  })
  const close = () => (app.worktreesOpen = false)
  function openWt(w: Worktree) {
    close()
    openWorktree(w.path)
  }
  function wtMenu(e: MouseEvent, w: Worktree) {
    const gone = w.bare || w.prunable !== null
    showMenu(e, worktreeMenuItems(w.path, {
      open: { label: 'Open in Stashwick', disabled: w.current || gone, action: () => openWt(w) },
      branch: w.branch,
      noEditor: gone,
      noReview: gone,
      noFinish: w.main || gone,
      beforeFinish: close,
      tail: [
        '-',
        { label: w.locked !== null ? 'Unlock' : 'Lock…', disabled: w.main, action: () => lockWorktree(w) },
        { label: 'Move…', disabled: w.main || w.locked !== null, action: () => moveWorktree(w) },
        '-',
        { label: 'Remove…', danger: true, disabled: w.main, action: () => removeWorktree(w) },
      ],
    }))
  }
  const stale = $derived(worktrees.some((w) => w.prunable !== null))
</script>

<Panel title="Worktrees" size="wide" onclose={close}>
  {#snippet actions()}
    {#if stale}<button onclick={pruneWorktrees} title="Forget worktrees whose folder was deleted">Prune Stale</button>{/if}
    <button onclick={() => newWorktree()}>New Worktree…</button>
  {/snippet}
  <div class="body">
    {#if wtError}<div class="empty err">{wtError}</div>{/if}
    {#each worktrees as w (w.path)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="srow row wrow" class:cur={w.current} oncontextmenu={(e) => wtMenu(e, w)} ondblclick={() => !w.current && w.prunable === null && !w.bare && openWt(w)}>
        <div class="grow wmain">
          <div class="row">
            <b class="ellipsis">{repoName(w.path)}</b>
            {#if w.main}<span class="tag">main</span>{/if}
            {#if w.current}<span class="tag on">current</span>{/if}
            {#if w.locked !== null}<span class="tag warn" title={w.locked || 'locked'}>🔒 locked</span>{/if}
            {#if w.prunable !== null}<span class="tag bad" title={w.prunable}>missing</span>{/if}
            <span class="mono branch ellipsis">
              {#if w.bare}(bare){:else if w.branch}⎇ {w.branch}{:else}detached {w.head ? short(w.head) : ''}{/if}
            </span>
          </div>
          <div class="dim small mono ellipsis selectable" title={w.path}>{w.path}</div>
        </div>
        {#if !w.current && !w.bare && w.prunable === null}<button onclick={() => openWt(w)} title="Switch Stashwick to this worktree">Open</button>{/if}
        {#if !w.bare && w.prunable === null}<button class="flat" onclick={() => openInEditor([w.path])} title="Open in editor">✎</button>{/if}
        <button class="flat" onclick={(e) => wtMenu(e, w)} title="More">⋯</button>
      </div>
    {:else}
      {#if !wtError}<div class="empty">Loading…</div>{/if}
    {/each}
    <div class="dim small hintline">A branch can be checked out in only one worktree at a time. Double-click to open, right-click for more.</div>
  </div>
</Panel>

<style>
  .wrow.cur {
    background: var(--sel);
  }
  .wmain .row {
    gap: 6px;
  }
  .branch {
    font-size: 12px;
    color: var(--fg2);
  }
  .tag {
    font-size: 10.5px;
    padding: 0 5px;
    border-radius: 4px;
    border: 1px solid var(--border2);
    color: var(--fg2);
  }
  .tag.on {
    color: var(--accent);
    border-color: var(--accent);
  }
  .tag.warn {
    color: var(--warn);
    border-color: var(--warn);
  }
  .tag.bad {
    border-color: var(--danger);
  }
</style>
