<script lang="ts">
  import Icon from './Icon.svelte'
  import { api, type Worktree } from '../lib/api'
  import { app, repo, showMenu, openWorktree, openInEditor } from '../lib/store.svelte'
  import { newWorktree, removeWorktree, lockWorktree, moveWorktree, pruneWorktrees, canFinish } from '../lib/worktreeActions'
  import { worktreeMenuItems } from '../lib/menus'
  import { short } from '../lib/ui'
  import { repoName } from '../lib/paths'
  import Panel from './Panel.svelte'
  import { t } from '../lib/i18n'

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
      api
        .worktreeList(repo()!)
        .then((w) => {
          worktrees = w
          wtError = ''
        })
        .catch((e) => {
          worktrees = []
          wtError = String(e)
        })
    }
  })
  const close = () => (app.worktreesOpen = false)
  function openWt(w: Worktree) {
    close()
    openWorktree(w.path)
  }
  function wtMenu(e: MouseEvent, w: Worktree) {
    const gone = w.bare || w.prunable !== null
    showMenu(
      e,
      worktreeMenuItems(w.path, {
        open: { label: t('panels.openInStashwick'), disabled: w.current || gone, action: () => openWt(w) },
        branch: w.branch,
        noFolder: gone,
        noReview: gone,
        main: w.main,
        noFinish:
          gone ||
          !canFinish(
            !w.main,
            w.branch,
            app.branches.find((b) => b.base),
          ),
        beforeFinish: close,
        tail: [
          '-',
          {
            label: w.locked !== null ? t('panels.unlockWorktree') : t('panels.lockWorktree'),
            disabled: w.main,
            action: () => lockWorktree(w),
          },
          { label: t('panels.moveWorktree'), disabled: w.main || w.locked !== null, action: () => moveWorktree(w) },
          '-',
          { label: t('panels.removeWorktree'), danger: true, disabled: w.main, action: () => removeWorktree(w) },
        ],
      }),
    )
  }
  const stale = $derived(worktrees.some((w) => w.prunable !== null))
</script>

<Panel title={t('panels.worktreesTitle')} size="wide" onclose={close}>
  {#snippet actions()}
    {#if stale}<button onclick={pruneWorktrees} title={t('panels.pruneStaleTooltip')}>{t('panels.pruneStale')}</button>{/if}
    <button onclick={() => newWorktree()}>{t('panels.newWorktree')}</button>
  {/snippet}
  <div class="body">
    {#if wtError}<div class="empty err">{wtError}</div>{/if}
    {#each worktrees as w (w.path)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="srow row wrow"
        class:cur={w.current}
        oncontextmenu={(e) => wtMenu(e, w)}
        ondblclick={() => !w.current && w.prunable === null && !w.bare && openWt(w)}
      >
        <div class="grow wmain">
          <div class="row">
            <b class="ellipsis">{repoName(w.path)}</b>
            {#if w.main}<span class="tag">{t('panels.tagMain')}</span>{/if}
            {#if w.current}<span class="tag on">{t('panels.tagCurrent')}</span>{/if}
            {#if w.locked !== null}<span class="tag warn" title={w.locked || t('panels.tagLocked')}>
                <Icon name="lock" inline />
                {t('panels.tagLocked')}
              </span>{/if}
            {#if w.prunable !== null}<span class="tag bad" title={w.prunable}>{t('panels.tagMissing')}</span>{/if}
            <span class="mono branch ellipsis">
              {#if w.bare}{t('panels.bare')}{:else if w.branch}<Icon name="branch" inline /> {w.branch}{:else}{t('panels.detachedAt', {
                  hash: w.head ? short(w.head) : '',
                })}{/if}
            </span>
          </div>
          <div class="dim small mono ellipsis selectable" title={w.path}>{w.path}</div>
        </div>
        {#if !w.current && !w.bare && w.prunable === null}<button onclick={() => openWt(w)} title={t('panels.openWorktreeTooltip')}>
            {t('common.open')}
          </button>{/if}
        {#if !w.bare && w.prunable === null}<button
            class="flat"
            onclick={() => openInEditor([w.path])}
            title={t('panels.openInEditorTooltip')}
          >
            <Icon name="edit" />
          </button>{/if}
        <button class="flat" onclick={(e) => wtMenu(e, w)} title={t('panels.more')}><Icon name="more" /></button>
      </div>
    {:else}
      {#if !wtError}<div class="empty">{t('common.loading')}</div>{/if}
    {/each}
    <div class="dim small hintline">{t('panels.worktreesHint')}</div>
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
