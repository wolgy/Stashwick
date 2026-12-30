<script lang="ts">
  import { tick } from 'svelte'
  import Icon from './Icon.svelte'
  import FolderLabel, { FOLDER_INDENT } from './FolderLabel.svelte'
  import type { ChangedFile } from '../lib/api'
  import { app, toggleGroupByDir } from '../lib/store.svelte'
  import { statusLetter, statusClass, flagStore } from '../lib/ui'
  import { splitPath, fileLabel } from '../lib/paths'
  import { fileTree, type TreeRow } from '../lib/filetree'
  import { counted, t } from '../lib/i18n'

  // Read-only list of changed files (status letter, rename, Folders tree toggle), used by the
  // Log details and the Compare tab. Status '?' is an untracked file. With `viewed` (Compare: review)
  // each file gets a Viewed checkbox, the header a progress count and a "Hide viewed" toggle.
  // ↑/↓ move through the list; Space marks the selected file as viewed.
  let {
    files,
    selected = null,
    onOpen,
    onMenu,
    title,
    empty = '',
    viewed = null,
    onViewed,
  }: {
    files: ChangedFile[]
    /** path of the file whose diff is shown */
    selected?: string | null
    onOpen: (f: ChangedFile) => void
    onMenu?: (f: ChangedFile, e: MouseEvent) => void
    /** the header; default "Changed files" */
    title?: string
    /** shown when there are no files */
    empty?: string
    /** paths of the files marked as viewed; null = no checkboxes */
    viewed?: Set<string> | null
    onViewed?: (f: ChangedFile, on: boolean) => void
  } = $props()

  const hideStore = flagStore('hideViewed', false)
  let hideViewed = $state(hideStore.get())
  function toggleHide() {
    hideViewed = !hideViewed
    hideStore.set(hideViewed)
  }
  const nViewed = $derived(viewed ? files.filter((f) => viewed.has(f.path)).length : 0)
  // lines added and deleted over the files that have counts (the Log's commit details); null: none have
  const totals = $derived.by(() => {
    let added = 0
    let deleted = 0
    let any = false
    for (const f of files)
      if (f.lines) {
        any = true
        added += f.lines.added
        deleted += f.lines.deleted
      }
    return any ? { added, deleted } : null
  })
  // hidden once viewed, except the file being shown (it goes when you move on)
  const shown = $derived(viewed && hideViewed ? files.filter((f) => !viewed.has(f.path) || f.path === selected) : files)
  let listEl = $state<HTMLDivElement>()

  let collapsedDirs = $state<Record<string, boolean>>({})
  const grouped = $derived(app.config.settings.groupByDir)
  const rows = $derived.by((): TreeRow<ChangedFile>[] =>
    grouped
      ? fileTree(
          shown,
          (f) => f.path,
          (k) => !!collapsedDirs[k],
        )
      : shown.map((f) => ({ kind: 'file', key: f.path, item: f, depth: 0 })),
  )
  // a vendor import can change tens of thousands of files: draw the first rows until asked
  const ROW_LIMIT = 2000
  let showAll = $state(false)
  $effect.pre(() => {
    files
    showAll = false
  })
  const drawn = $derived(showAll ? rows : rows.slice(0, ROW_LIMIT))
  // ◀ ▶ in a diff window follow the order on screen
  const visible = $derived(drawn.flatMap((r) => (r.kind === 'file' ? [r.item] : [])))

  /** Open the previous (-1) or next (1) visible file after the selected one; `unviewed`: skip viewed files. */
  export function step(d: number, unviewed = false) {
    const i = visible.findIndex((f) => f.path === selected)
    for (let k = 1; k <= visible.length; k++) {
      const n = visible[i < 0 ? (d > 0 ? k - 1 : visible.length - k) : i + d * k]
      if (!n) return false
      if (unviewed && viewed?.has(n.path)) continue
      onOpen(n)
      tick().then(() => listEl?.querySelector('.cfile.on')?.scrollIntoView({ block: 'nearest' }))
      return true
    }
    return false
  }

  function onKey(e: KeyboardEvent) {
    // a focused Viewed checkbox handles Space itself
    if (e.metaKey || e.ctrlKey || e.altKey || e.target instanceof HTMLInputElement) return
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      step(e.key === 'ArrowDown' ? 1 : -1)
    } else if (e.key === ' ' && viewed && onViewed && selected) {
      e.preventDefault()
      const f = files.find((x) => x.path === selected)
      if (f) onViewed(f, !viewed.has(f.path))
    }
  }

  const statusName = (s: string): string | undefined =>
    ({
      A: t('commit.statusAdded'),
      M: t('commit.statusModified'),
      D: t('commit.statusDeleted'),
      R: t('commit.statusRenamed'),
      C: t('commit.statusCopied'),
      T: t('commit.statusTypeChanged'),
      '?': t('commit.statusUntracked'),
    })[s]
</script>

{#snippet counts(l: { added: number; deleted: number })}
  <span class="lines small" title={t('commit.lineCountsTip', { added: l.added, deleted: l.deleted })}>
    {#if l.added}<span class="l-add">+{l.added}</span>{/if}
    {#if l.deleted}<span class="l-del">−{l.deleted}</span>{/if}
  </span>
{/snippet}

<div class="changed">
  <div class="files-head section-title row">
    <span class="grow ellipsis">{title ?? t('commit.changedFiles')} <span class="dim">{files.length}</span></span>
    {#if totals}{@render counts(totals)}{/if}
    {#if viewed && files.length}
      <span class="progress" class:done={nViewed === files.length} title={t('commit.viewedTip')}>
        {t('commit.viewedProgress', { viewed: nViewed, total: files.length })}
      </span>
      <button
        class="flat tiny"
        class:on={hideViewed}
        title={hideViewed ? t('commit.showViewedTip') : t('commit.hideViewedTip')}
        onclick={toggleHide}
      >
        {t('commit.hideViewed')}
      </button>
    {/if}
    <button
      class="flat tiny"
      class:on={grouped}
      title={grouped ? t('commit.groupedByDirTip') : t('commit.groupByDirTip')}
      onclick={toggleGroupByDir}
    >
      <Icon name="folder" inline />
      {t('commit.folders')}
    </button>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="cfiles" bind:this={listEl} tabindex="0" onkeydown={onKey} role="listbox">
    {#if !files.length && empty}<div class="empty">{empty}</div>
    {:else if !shown.length && files.length}<div class="empty">{t('commit.allViewed', { count: files.length })}</div>{/if}
    {#each drawn as row (row.key)}
      {#if row.kind === 'dir'}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="cfile row cdir"
          style="padding-left:{10 + row.depth * 16}px"
          title={row.dir}
          onclick={() => (collapsedDirs[row.key] = !collapsedDirs[row.key])}
        >
          <FolderLabel open={!collapsedDirs[row.key]} name={row.name} />
          <span class="dim small">{row.count}</span>
        </div>
      {:else}
        {@const f = row.item}
        {@const sp = splitPath(f.path)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="cfile row"
          style="padding-left:{10 + row.depth * 16 + (grouped ? FOLDER_INDENT : 0)}px"
          class:on={selected === f.path}
          class:viewed={viewed?.has(f.path)}
          onclick={() => onOpen(f)}
          oncontextmenu={(e) => onMenu?.(f, e)}
          title={t('commit.fileStatusTip', { status: statusName(f.status) ?? f.status, file: fileLabel(f) })}
        >
          {#if viewed}
            <input
              type="checkbox"
              class="vbox"
              checked={viewed.has(f.path)}
              title={t('commit.viewedCheckboxTip')}
              onclick={(e) => {
                e.stopPropagation()
                onViewed?.(f, !viewed.has(f.path))
              }}
            />
          {/if}
          <span class="st st-{statusClass(f.status)}">{statusLetter(f.status)}</span>
          <span class="fname fname-{statusClass(f.status)} ellipsis">{sp.name}</span>
          <span class="dim ellipsis grow small">{grouped ? '' : sp.dir}</span>
          {#if f.lines}{@render counts(f.lines)}{/if}
        </div>
      {/if}
    {/each}
    {#if drawn.length < rows.length}
      <div class="more row dim small">
        {t('commit.moreRowsHidden', counted(rows.length - drawn.length))}
        <button class="flat small" onclick={() => (showAll = true)}>{t('commit.showAll')}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .lines {
    flex: none;
    display: inline-flex;
    gap: 4px;
    font-variant-numeric: tabular-nums;
  }
  .l-add {
    color: var(--ok);
  }
  .l-del {
    color: var(--danger-text);
  }
  .more {
    gap: 8px;
    padding: 4px 24px;
  }
  .changed {
    flex: 1;
    min-height: 80px;
    display: flex;
    flex-direction: column;
  }
  .cfiles {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .cfile {
    padding: 2px 10px;
    gap: 6px;
    height: 22px;
    cursor: pointer;
  }
  .cfile:hover {
    background: var(--hover);
  }
  .cfile.on {
    background: var(--sel);
  }
  .cfiles:focus {
    outline: none;
  }
  .cfile.viewed .fname,
  .cfile.viewed .st {
    opacity: 0.55;
  }
  .vbox {
    margin: 0;
    flex: none;
  }
  .progress {
    flex: none;
    font-size: 11px;
    text-transform: none;
    letter-spacing: normal;
    font-weight: normal;
    color: var(--fg2);
  }
  .progress.done {
    color: var(--ok);
  }
  .cdir {
    gap: 4px;
  }
  .files-head button {
    text-transform: none;
    letter-spacing: normal;
    font-weight: normal;
  }
  .files-head .on {
    background: var(--sel);
  }
  .fname {
    flex: none;
    max-width: 65%;
  }
  .small {
    font-size: 11px;
  }
  .tiny {
    padding: 0 4px;
    font-size: 11px;
  }
  .empty {
    height: auto;
  }
</style>
