<script lang="ts">
  import { tick } from 'svelte'
  import type { ChangedFile } from '../lib/api'
  import { app, toggleGroupByDir } from '../lib/store.svelte'
  import { splitPath, statusLetter, statusClass, fileLabel, flagStore } from '../lib/ui'
  import { fileTree, type TreeRow } from '../lib/filetree'

  // Read-only list of changed files (status letter, rename, 🗀 Folders tree toggle), used by the
  // Log details and the Compare tab. Status '?' is an untracked file. With `viewed` (Compare: review)
  // each file gets a Viewed checkbox, the header a progress count and a "Hide viewed" toggle.
  // ↑/↓ move through the list; Space marks the selected file as viewed.
  let {
    files,
    selected = null,
    onOpen,
    onMenu,
    title = 'Changed files',
    empty = '',
    viewed = null,
    onViewed,
  }: {
    files: ChangedFile[]
    /** path of the file whose diff is shown */
    selected?: string | null
    onOpen: (f: ChangedFile) => void
    onMenu?: (f: ChangedFile, e: MouseEvent) => void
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
  // hidden once viewed, except the file being shown (it goes when you move on)
  const shown = $derived(viewed && hideViewed ? files.filter((f) => !viewed.has(f.path) || f.path === selected) : files)
  let listEl = $state<HTMLDivElement>()

  let collapsedDirs = $state<Record<string, boolean>>({})
  const grouped = $derived(app.config.settings.groupByDir)
  const rows = $derived.by((): TreeRow<ChangedFile>[] =>
    grouped ? fileTree(shown, (f) => f.path, (k) => !!collapsedDirs[k]) : shown.map((f) => ({ kind: 'file', key: f.path, item: f, depth: 0 })),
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

  const statusName: Record<string, string> = { A: 'Added', M: 'Modified', D: 'Deleted', R: 'Renamed', C: 'Copied', T: 'Type changed', '?': 'Untracked' }
</script>

<div class="changed">
  <div class="files-head section-title row">
    <span class="grow ellipsis">{title} <span class="dim">{files.length}</span></span>
    {#if viewed && files.length}
      <span class="progress" class:done={nViewed === files.length} title="Files marked as viewed. A file whose change differs from when you marked it is unmarked again.">{nViewed}/{files.length} viewed</span>
      <button class="flat tiny" class:on={hideViewed} title={hideViewed ? 'Show viewed files' : 'Hide viewed files'} onclick={toggleHide}>Hide viewed</button>
    {/if}
    <button class="flat tiny" class:on={grouped} title={grouped ? 'Grouped by directory — click for a flat list' : 'Group by directory'} onclick={toggleGroupByDir}>🗀 Folders</button>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="cfiles" bind:this={listEl} tabindex="0" onkeydown={onKey} role="listbox">
    {#if !files.length && empty}<div class="empty">{empty}</div>
    {:else if !shown.length && files.length}<div class="empty">All {files.length} files viewed</div>{/if}
    {#each drawn as row (row.key)}
      {#if row.kind === 'dir'}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="cfile row cdir" style="padding-left:{10 + row.depth * 16}px" title={row.dir} onclick={() => (collapsedDirs[row.key] = !collapsedDirs[row.key])}>
          <span class="caret dim">{collapsedDirs[row.key] ? '▸' : '▾'}</span>
          <span class="ellipsis">🗀 {row.name}</span>
          <span class="dim small">{row.count}</span>
        </div>
      {:else}
        {@const f = row.item}
        {@const sp = splitPath(f.path)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div
          class="cfile row"
          style="padding-left:{10 + row.depth * 16 + (grouped ? 14 : 0)}px"
          class:on={selected === f.path}
          class:viewed={viewed?.has(f.path)}
          onclick={() => onOpen(f)}
          oncontextmenu={(e) => onMenu?.(f, e)}
          title={(statusName[f.status] ?? f.status) + ': ' + fileLabel(f)}
        >
          {#if viewed}
            <input
              type="checkbox"
              class="vbox"
              checked={viewed.has(f.path)}
              title="Viewed (Space)"
              onclick={(e) => {
                e.stopPropagation()
                onViewed?.(f, !viewed.has(f.path))
              }}
            />
          {/if}
          <span class="st st-{statusClass(f.status)}">{statusLetter(f.status)}</span>
          <span class="fname fname-{statusClass(f.status)} ellipsis">{sp.name}</span>
          <span class="dim ellipsis grow small">{grouped ? '' : sp.dir}</span>
        </div>
      {/if}
    {/each}
    {#if drawn.length < rows.length}
      <div class="more row dim small">
        {(rows.length - drawn.length).toLocaleString()} more rows not shown.
        <button class="flat small" onclick={() => (showAll = true)}>Show all</button>
      </div>
    {/if}
  </div>
</div>

<style>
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
  .caret {
    width: 10px;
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
