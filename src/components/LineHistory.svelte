<script lang="ts">
  import Icon from './Icon.svelte'
  import DiffView from './DiffView.svelte'
  import { api, type LineHistory } from '../lib/api'
  import { showInLog } from '../lib/actions'
  import { fmtDate, listNav, short } from '../lib/ui'
  import { splitPath } from '../lib/paths'
  import { t } from '../lib/i18n'

  /**
   * The commits that changed lines `start`–`end` of `path` (git log -L), newest first, each with its
   * change to those lines. `rev`: the revision the lines are in (null: the working tree).
   */
  let {
    repo,
    path,
    rev,
    start,
    end,
    onClose,
  }: { repo: string; path: string; rev: string | null; start: number; end: number; onClose: () => void } = $props()

  let data = $state.raw<LineHistory | null>(null)
  let error = $state<string | null>(null)
  let sel = $state(0)

  $effect(() => {
    let gone = false
    data = null
    error = null
    sel = 0
    api.lineHistory(repo, path, rev, start, end).then(
      (h) => !gone && (data = h),
      (e) => !gone && (error = String(e)),
    )
    return () => (gone = true)
  })

  const change = $derived(data?.changes[sel] ?? null)
  const lines = $derived(start === end ? t('annotate.lineN', { line: start }) : t('annotate.linesNM', { start, end }))

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose()
    else if (data) sel = listNav(e, sel, data.changes.length) ?? sel
  }
</script>

<svelte:window onkeydown={onKey} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="modal-back" onclick={(e) => e.target === e.currentTarget && onClose()}>
  <div class="modal">
    <div class="modal-head row">
      <span class="grow ellipsis">
        <b>{splitPath(path).name}</b> <span class="dim">· {lines} · {t('annotate.lineHistory')}</span>
        {#if data && !rev && (data.start !== start || data.end !== end)}
          <span class="dim small" title={t('annotate.inHeadTip')}>({t('annotate.inHead', { start: data.start, end: data.end })})</span>
        {/if}
      </span>
      <button class="flat" onclick={onClose} title={t('common.close')}><Icon name="close" /></button>
    </div>
    {#if error}
      <div class="empty">{error}</div>
    {:else if !data}
      <div class="empty dim">{t('annotate.lineHistoryLoading')}</div>
    {:else if !data.changes.length}
      <div class="empty dim">{t('annotate.lineHistoryNone')}</div>
    {:else}
      <div class="body row">
        <div class="list">
          {#each data.changes as c, i (c.hash)}
            <button
              class="item"
              class:on={i === sel}
              onclick={() => (sel = i)}
              ondblclick={() => showInLog(c.hash)}
              title={t('annotate.lineHistoryItemTip')}
            >
              <span class="ellipsis">{c.subject}</span>
              <span class="ellipsis dim small"><span class="mono">{short(c.hash)}</span> · {c.author} · {fmtDate(c.time)}</span>
            </button>
          {/each}
          {#if data.truncated}<div class="dim small more">{t('annotate.lineHistoryTruncated', { count: data.changes.length })}</div>{/if}
        </div>
        <div class="diff">
          {#if change}
            <DiffView diff={change.diff} {path} mode="readonly" title={`${short(change.hash)} ${change.subject}`} />
          {/if}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .modal-head {
    gap: 8px;
  }
  .body {
    flex: 1;
    min-height: 0;
    align-items: stretch;
  }
  .list {
    width: 340px;
    flex: none;
    overflow: auto;
    border-right: 1px solid var(--border);
    padding: 4px;
  }
  .item {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    border-radius: 4px;
    padding: 4px 8px;
    gap: 1px;
  }
  .item:hover {
    background: var(--hover);
  }
  .item.on {
    background: var(--sel);
  }
  .small {
    font-size: 11.5px;
  }
  .more {
    padding: 6px 8px;
  }
  .diff {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }
  .empty {
    padding: 24px;
  }
</style>
