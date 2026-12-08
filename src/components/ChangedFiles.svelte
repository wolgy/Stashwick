<script lang="ts">
  import type { ChangedFile } from '../lib/api'
  import { app, saveConfig } from '../lib/store.svelte'
  import { splitPath } from '../lib/ui'
  import { fileTree, type TreeRow } from '../lib/filetree'

  // Read-only list of changed files (status letter, rename, 🗀 Folders tree toggle), used by the
  // Log details and the Compare tab. Status '?' is an untracked file.
  let {
    files,
    selected = null,
    onOpen,
    onMenu,
    title = 'Changed files',
    empty = '',
  }: {
    files: ChangedFile[]
    /** path of the file whose diff is shown */
    selected?: string | null
    onOpen: (f: ChangedFile) => void
    onMenu?: (f: ChangedFile, e: MouseEvent) => void
    title?: string
    /** shown when there are no files */
    empty?: string
  } = $props()

  let collapsedDirs = $state<Record<string, boolean>>({})
  const grouped = $derived(app.config.settings.groupByDir)
  const rows = $derived.by((): TreeRow<ChangedFile>[] =>
    grouped ? fileTree(files, (f) => f.path, (k) => !!collapsedDirs[k]) : files.map((f) => ({ kind: 'file', key: f.path, item: f, depth: 0 })),
  )
  // ◀ ▶ in a diff window follow the order on screen
  const visible = $derived(rows.flatMap((r) => (r.kind === 'file' ? [r.item] : [])))

  function toggleGrouping() {
    app.config.settings.groupByDir = !grouped
    saveConfig()
  }

  /** Open the previous (-1) or next (1) visible file after the selected one. */
  export function step(d: number) {
    const i = visible.findIndex((f) => f.path === selected)
    const n = visible[i < 0 ? (d > 0 ? 0 : visible.length - 1) : i + d]
    if (n) onOpen(n)
  }

  const statusName: Record<string, string> = { A: 'Added', M: 'Modified', D: 'Deleted', R: 'Renamed', C: 'Copied', T: 'Type changed', '?': 'Untracked' }
  const letter = (s: string) => (s === '?' ? 'U' : s)
  const cls = (s: string) => (s === '?' ? 'Q' : s)
</script>

<div class="changed">
  <div class="files-head section-title row">
    <span class="grow">{title} <span class="dim">{files.length}</span></span>
    <button class="flat tiny" class:on={grouped} title={grouped ? 'Grouped by directory — click for a flat list' : 'Group by directory'} onclick={toggleGrouping}>🗀 Folders</button>
  </div>
  <div class="cfiles">
    {#if !files.length && empty}<div class="empty">{empty}</div>{/if}
    {#each rows as row (row.key)}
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
          onclick={() => onOpen(f)}
          oncontextmenu={(e) => onMenu?.(f, e)}
          title={(statusName[f.status] ?? f.status) + ': ' + (f.origPath ? `${f.origPath} → ` : '') + f.path}
        >
          <span class="st st-{cls(f.status)}">{letter(f.status)}</span>
          <span class="fname fname-{cls(f.status)} ellipsis">{sp.name}</span>
          <span class="dim ellipsis grow small">{grouped ? '' : sp.dir}</span>
        </div>
      {/if}
    {/each}
  </div>
</div>

<style>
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
