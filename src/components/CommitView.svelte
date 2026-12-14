<script lang="ts">
  import { untrack } from 'svelte'
  import { api, noteDiff, INDEX_REV, type FileDiff, type FileStatus } from '../lib/api'
  import { app, op, repo, confirm, toast, showMenu, openInEditor, refreshStatus, toggleGroupByDir, type MenuItem } from '../lib/store.svelte'
  import { addToGitignore, annotate, showHistory, acceptSide, commitChanges } from '../lib/actions'
  import { splitter, copyText, splitPath, plural, statusLetter, statusClass, mod, modLabel, fileLabel, maybeChanged } from '../lib/ui'
  import { fileTree, inDir, type TreeRow } from '../lib/filetree'
  import { resizable } from '../lib/resizable.svelte'
  import DiffView from './DiffView.svelte'

  type Group = 'conflicts' | 'staged' | 'changes' | 'untracked'
  interface Entry {
    group: Group
    f: FileStatus
    code: string
  }

  const left = resizable('commit.left', 380, 260, 900)
  // the splitter is above the commit box: dragging up grows it
  const box = resizable('commit.box', 170, 110, 500, { axis: 'y', invert: true })

  let selectedKey = $state<string | null>(null)
  let multi = $state(new Set<string>())
  let anchor: string | null = null
  let diff = $state.raw<FileDiff | null>(null) // only replaced; large diffs would be proxied line by line
  let collapsed = $state<Record<string, boolean>>({})
  let collapsedDirs = $state<Record<string, boolean>>({})

  const drafts: Record<string, string> = {}
  let message = $state('')
  let amend = $state(false)
  let signoff = $state(false)
  let lastRepo: string | null = null

  const files = $derived(app.status?.files ?? [])
  const groups = $derived.by(() => {
    const g: Record<Group, Entry[]> = { conflicts: [], staged: [], changes: [], untracked: [] }
    for (const f of files) {
      if (f.conflict) g.conflicts.push({ group: 'conflicts', f, code: 'U' })
      else if (f.untracked) g.untracked.push({ group: 'untracked', f, code: '?' })
      else {
        if (f.index !== ' ') g.staged.push({ group: 'staged', f, code: f.index })
        if (f.worktree !== ' ') g.changes.push({ group: 'changes', f, code: f.worktree })
      }
    }
    return g
  })
  const entryKey = (e: Entry) => `${e.group}\u0000${e.f.path}`
  const grouped = $derived(app.config.settings.groupByDir)
  // what each group shows: a flat list, or a directory tree (file keys equal entryKey)
  const rows = $derived.by(() => {
    const r = {} as Record<Group, TreeRow<Entry>[]>
    for (const g of Object.keys(groups) as Group[]) {
      r[g] = grouped
        ? fileTree(groups[g], (e) => e.f.path, (k) => !!collapsedDirs[k], `${g}\u0000`)
        : groups[g].map((e) => ({ kind: 'file' as const, key: entryKey(e), item: e, depth: 0 }))
    }
    return r
  })
  // rows rendered per group until "Show all": a new untracked folder can bring tens of thousands
  const ROW_LIMIT = 2000
  let showAllRows = $state<Partial<Record<Group, boolean>>>({})
  const shown = $derived(
    Object.fromEntries((Object.keys(rows) as Group[]).map((g) => [g, showAllRows[g] ? rows[g] : rows[g].slice(0, ROW_LIMIT)])) as Record<Group, TreeRow<Entry>[]>,
  )
  // visible files in screen order, for keyboard navigation and Shift-click ranges
  const ordered = $derived(
    (['conflicts', 'staged', 'changes', 'untracked'] as Group[]).flatMap((g) =>
      collapsed[g] ? [] : shown[g].flatMap((row) => (row.kind === 'file' ? [row.item] : [])),
    ),
  )
  const selectedEntry = $derived(ordered.find((e) => entryKey(e) === selectedKey) ?? null)

  // keep commit message per repository
  $effect(() => {
    const r = app.config.activeRepo
    if (r === lastRepo) return
    if (lastRepo) drafts[lastRepo] = message
    message = (r && drafts[r]) || ''
    amend = false
    lastRepo = r
    selectedKey = null
    multi = new Set()
    diff = null
  })

  // (re)load diff for selection whenever status changes, unless the watcher saw only other files
  // change (an editor or agent saving files would otherwise reload a big diff on every save)
  let diffReq = 0
  let diffKey = ''
  $effect(() => {
    const e = selectedEntry
    app.status
    const r = repo()
    if (!e || !r) {
      diff = null
      diffKey = ''
      return
    }
    const key = `${r}\0${entryKey(e)}\0${e.f.index}${e.f.worktree}\0${e.f.origPath ?? ''}`
    if (key === diffKey && diff && !maybeChanged(untrack(() => app.statusFiles), e.f.path, e.f.origPath)) return
    diffKey = key
    if (e.group === 'conflicts') {
      diff = noteDiff('This file has merge conflicts. Double-click it or press "Resolve" to open the merge tool.')
      return
    }
    const id = ++diffReq
    api
      .fileDiff(r, e.f.path, e.f.origPath, e.group === 'staged', e.group === 'untracked')
      .then((d) => {
        if (id !== diffReq) return
        // skip identical reloads (background polling) so the view doesn't flicker
        if (diff && d.fingerprint && d.fingerprint === diff.fingerprint && d.hunks.length === diff.hunks.length) return
        diff = d
      })
      .catch((err) => id === diffReq && (diff = noteDiff(String(err))))
  })

  function click(e: Entry, ev: MouseEvent) {
    const k = entryKey(e)
    if (ev.shiftKey && anchor) {
      const keys = ordered.map(entryKey)
      const [a, b] = [keys.indexOf(anchor), keys.indexOf(k)].sort((x, y) => x - y)
      multi = new Set(keys.slice(a, b + 1))
    } else if (mod(ev)) {
      const n = new Set(multi)
      n.has(k) ? n.delete(k) : n.add(k)
      multi = n
      anchor = k
    } else {
      multi = new Set([k])
      anchor = k
    }
    selectedKey = k
  }

  function targets(e: Entry): Entry[] {
    const k = entryKey(e)
    if (multi.has(k)) return ordered.filter((x) => multi.has(entryKey(x)))
    return [e]
  }

  const pathsOf = (es: Entry[]) => [...new Set(es.flatMap((e) => (e.f.origPath && e.group === 'staged' ? [e.f.path, e.f.origPath] : [e.f.path])))]

  /** Leave out files whose name isn't valid UTF-8: git can't find them by the name we have. */
  function actionable(es: Entry[]) {
    const bad = es.filter((e) => e.f.badName).length
    if (bad) toast('error', `${plural(bad, 'file')} left out: the name isn't valid UTF-8. Use a terminal for ${bad === 1 ? 'it' : 'them'}.`)
    return bad ? es.filter((e) => !e.f.badName) : es
  }

  async function stage(es: Entry[]) {
    es = actionable(es)
    if (!es.length) return
    await op(`Stage ${plural(es.length, 'file')}`, (r) => api.stage(r, pathsOf(es)))
  }
  async function unstage(es: Entry[]) {
    es = actionable(es)
    if (!es.length) return
    await op(`Unstage ${plural(es.length, 'file')}`, (r) => api.unstage(r, pathsOf(es)))
  }
  async function rollback(es: Entry[]) {
    es = actionable(es)
    if (!es.length) return
    const fs = [...new Map(es.map((e) => [e.f.path, e.f])).values()]
    const deleting = fs.filter((f) => f.untracked || f.index === 'A')
    const msg =
      `Roll back ${plural(fs.length, 'file')} to HEAD? Local changes (staged and unstaged) will be lost.` +
      (deleting.length ? `\n\n${plural(deleting.length, 'new file')} will be deleted from disk.` : '')
    if (!(await confirm('Rollback Changes', msg, 'Rollback', true, fs.map((f) => f.path).join('\n')))) return
    await op('Rollback', (r) => api.rollback(r, fs))
  }

  async function applyLines(action: 'stage' | 'unstage' | 'discard', sel: { hunk: number; line: number }[]) {
    const e = selectedEntry
    if (!e || !diff || !sel.length) return
    // the diff `sel` was made on: if the file changes while the dialog is open, the backend refuses
    const fingerprint = diff.fingerprint
    if (action === 'discard' && !(await confirm('Rollback Lines', `Discard ${plural(sel.length, 'changed line')} from the working tree? This cannot be undone.`, 'Rollback', true))) return
    const label = action === 'stage' ? 'Stage lines' : action === 'unstage' ? 'Unstage lines' : 'Rollback lines'
    await op(label, (r) => api.applyLines(r, e.f.path, e.f.origPath, action, fingerprint, sel))
  }

  // tracked files only; a file deleted in the working tree or the index is annotated as in HEAD
  const canAnnotate = (e: Entry | null) => !!e && (e.group === 'staged' || e.group === 'changes') && !(e.f.index === 'A' && e.f.worktree === 'D')
  /** the two sides of an entry's diff, for annotating them in the diff view */
  function blameSides(e: Entry | null) {
    const r = repo()
    if (!r || !e || !canAnnotate(e)) return undefined
    const f = e.f
    return e.group === 'staged'
      ? { old: f.index === 'A' ? null : { repo: r, path: f.origPath ?? f.path, rev: 'HEAD' }, new: f.index === 'D' ? null : { repo: r, path: f.path, rev: INDEX_REV } }
      : { old: { repo: r, path: f.path, rev: INDEX_REV }, new: f.worktree === 'D' ? null : { repo: r, path: f.path, rev: null } }
  }
  function annotateEntry(e: Entry) {
    annotate(e.f.path, e.f.worktree === 'D' || e.f.index === 'D' ? 'HEAD' : null)
  }

  function menu(e: Entry, ev: MouseEvent) {
    if (!multi.has(entryKey(e))) click(e, ev)
    const ts = targets(e)
    const items: (MenuItem | '-')[] = []
    if (e.group === 'conflicts') {
      items.push(
        { label: 'Resolve Conflict…', action: () => (app.mergeFile = e.f.path) },
        { label: `Accept ${app.status?.state.oursLabel ?? 'Yours'}`, action: () => acceptSide(e.f.path, 'ours') },
        { label: `Accept ${app.status?.state.theirsLabel ?? 'Theirs'}`, action: () => acceptSide(e.f.path, 'theirs') },
        { label: 'Mark as Resolved (stage as-is)', action: () => stage(ts) },
        '-',
      )
    } else {
      const canStage = ts.some((t) => t.group !== 'staged')
      const canUnstage = ts.some((t) => t.group === 'staged')
      if (canStage) items.push({ label: 'Stage', action: () => stage(ts.filter((t) => t.group !== 'staged')) })
      if (canUnstage) items.push({ label: 'Unstage', action: () => unstage(ts.filter((t) => t.group === 'staged')) })
      items.push({ label: 'Rollback…', danger: true, action: () => rollback(ts) }, '-')
      if (e.group === 'untracked') {
        const un = ts.filter((t) => t.group === 'untracked').map((t) => t.f.path)
        items.push({ label: 'Add to .gitignore…', action: () => addToGitignore(un) }, '-')
      }
    }
    items.push(
      { label: 'Open in Editor', action: () => openInEditor(ts.map((t) => t.f.path)) },
      { label: 'Annotate with Git Blame', disabled: !canAnnotate(e), action: () => annotateEntry(e) },
      { label: 'Show History', disabled: e.group === 'untracked', action: () => showHistory(e.f.path) },
      { label: 'Copy Path', action: () => copyText(ts.map((t) => t.f.path).join('\n')) },
    )
    showMenu(ev, items)
  }

  /** `dir`: the folder row that was right-clicked (folder tree), if any */
  function groupMenu(g: Group, ev: MouseEvent, es = groups[g], dir?: string) {
    const items: (MenuItem | '-')[] = []
    if (g === 'staged') items.push({ label: 'Unstage All', action: () => unstage(es) })
    else if (g !== 'conflicts') items.push({ label: 'Stage All', action: () => stage(es) }, { label: 'Rollback All…', danger: true, action: () => rollback(es) })
    if (g === 'untracked' && dir !== undefined) items.push('-', { label: 'Add to .gitignore…', action: () => addToGitignore([], [dir]) })
    if (es !== groups[g]) items.push('-', { label: 'Open in Editor', action: () => openInEditor(es.map((e) => e.f.path)) })
    showMenu(ev, items)
  }

  function onAmend() {
    if (amend && !message.trim() && repo()) {
      api
        .lastMessage(repo()!)
        .then((m) => {
          if (amend && !message.trim()) message = m
        })
        // no commit yet: nothing to prefill (committing says why it can't amend)
        .catch(() => {})
    }
  }

  async function commit(andPush = false) {
    const r = repo()
    // offered for "Stage all" when nothing is staged (names git can't be given are left out)
    const unstaged = [...groups.changes, ...groups.untracked].filter((e) => !e.f.badName)
    const done = await commitChanges(message, { amend, signoff, andPush, conflicts: groups.conflicts.length, staged: groups.staged.length, unstaged: pathsOf(unstaged) })
    if (!done) return
    message = ''
    if (r) drafts[r] = ''
    amend = false
  }

  function onMsgKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && mod(e)) {
      e.preventDefault()
      commit(e.shiftKey)
    }
  }

  function fileKey(e: KeyboardEvent) {
    if (!['ArrowDown', 'ArrowUp'].includes(e.key) && e.key !== ' ' && e.key !== 'Enter') return
    e.preventDefault()
    const keys = ordered.map(entryKey)
    const i = selectedKey ? keys.indexOf(selectedKey) : -1
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const n = keys[Math.max(0, Math.min(keys.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))]
      if (n) {
        selectedKey = n
        multi = new Set([n])
        anchor = n
        document.querySelector(`[data-key="${CSS.escape(n)}"]`)?.scrollIntoView({ block: 'nearest' })
      }
    } else if (e.key === ' ' && selectedEntry) {
      const ts = targets(selectedEntry)
      ts.every((t) => t.group === 'staged') ? unstage(ts) : stage(ts.filter((t) => t.group !== 'staged'))
    } else if (e.key === 'Enter' && selectedEntry) {
      selectedEntry.group === 'conflicts' ? (app.mergeFile = selectedEntry.f.path) : openInEditor([selectedEntry.f.path])
    }
  }

  const titles: Record<Group, string> = { conflicts: 'Merge Conflicts', staged: 'Staged', changes: 'Changes', untracked: 'Unversioned Files' }
</script>

<div class="commitview">
  <div class="left" style="width:{left.size}px">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="files" tabindex="0" onkeydown={fileKey} role="listbox">
      <div class="toolbar row">
        <button class="icon" title="Refresh (F5)" onclick={refreshStatus}>⟳</button>
        <button class="icon" title="Stage all" disabled={!groups.changes.length && !groups.untracked.length} onclick={() => stage([...groups.changes, ...groups.untracked])}>＋ Stage All</button>
        <button class="icon" title="Unstage all" disabled={!groups.staged.length} onclick={() => unstage(groups.staged)}>－ Unstage All</button>
        <span class="grow"></span>
        <button class="icon" class:on={grouped} title={grouped ? 'Grouped by directory — click for a flat list' : 'Group by directory'} onclick={toggleGroupByDir}>🗀 Folders</button>
        <span class="dim small">{plural(files.length, 'file')}</span>
      </div>
      {#if !app.status}
        <div class="empty">Loading…</div>
      {:else if !files.length}
        <div class="empty">
          <div>
            <div style="font-size:28px">✓</div>
            Working tree clean
          </div>
        </div>
      {/if}
      {#each ['conflicts', 'staged', 'changes', 'untracked'] as const as g}
        {#if groups[g].length}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="group-head row" class:conflict={g === 'conflicts'} onclick={() => (collapsed[g] = !collapsed[g])} oncontextmenu={(e) => groupMenu(g, e)}>
            <span class="caret">{collapsed[g] ? '▸' : '▾'}</span>
            <span class="grow">{titles[g]} <span class="dim">{groups[g].length}</span></span>
            {#if g === 'staged'}
              <button class="icon small" title="Unstage all" onclick={(e) => { e.stopPropagation(); unstage(groups.staged) }}>－</button>
            {:else if g !== 'conflicts'}
              <button class="icon small" title="Stage all" onclick={(e) => { e.stopPropagation(); stage(groups[g]) }}>＋</button>
            {/if}
          </div>
          {#if !collapsed[g]}
            {#each shown[g] as row (row.key)}
              {#if row.kind === 'dir'}
                <!-- the folder's files only when acted on: computing them per folder row per render costs folders × files -->
                {@const es = () => inDir(groups[g], (x) => x.f.path, row.dir)}
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
                <div class="dir-row row" style="padding-left:{24 + row.depth * 16}px" title={row.dir} onclick={() => (collapsedDirs[row.key] = !collapsedDirs[row.key])} oncontextmenu={(ev) => groupMenu(g, ev, es(), row.dir)}>
                  <span class="caret">{collapsedDirs[row.key] ? '▸' : '▾'}</span>
                  <span class="ellipsis">🗀 {row.name}</span>
                  <span class="dim small grow">{row.count}</span>
                  <span class="acts">
                    {#if g === 'staged'}
                      <button class="mini" title="Unstage folder" onclick={(ev) => { ev.stopPropagation(); unstage(es()) }}>－</button>
                    {:else if g !== 'conflicts'}
                      <button class="mini" title="Rollback folder" onclick={(ev) => { ev.stopPropagation(); rollback(es()) }}>↺</button>
                      <button class="mini" title="Stage folder" onclick={(ev) => { ev.stopPropagation(); stage(es()) }}>＋</button>
                    {/if}
                  </span>
                </div>
              {:else}
              {@const e = row.item}
              {@const k = row.key}
              {@const sp = splitPath(e.f.path)}
              {@const cls = statusClass(e.code)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <div
                class="file row"
                style="padding-left:{24 + row.depth * 16 + (grouped ? 14 : 0)}px"
                class:sel={multi.has(k)}
                class:focus={selectedKey === k}
                data-key={k}
                onclick={(ev) => click(e, ev)}
                ondblclick={() => (e.group === 'conflicts' ? (app.mergeFile = e.f.path) : openInEditor([e.f.path]))}
                oncontextmenu={(ev) => menu(e, ev)}
                title={fileLabel(e.f) + (e.f.badName ? "\nThis name isn't valid UTF-8: Stashwick can't stage or roll back the file" : '')}
              >
                <span class="st st-{cls}">{statusLetter(e.code)}</span>
                <span class="fname fname-{cls}">{sp.name}</span>
                <span class="dir dim ellipsis grow">{e.f.origPath && e.group === 'staged' ? `← ${e.f.origPath}` : grouped ? '' : sp.dir}</span>
                <span class="acts">
                  {#if e.group === 'conflicts'}
                    <button class="mini primary" onclick={(ev) => { ev.stopPropagation(); app.mergeFile = e.f.path }}>Resolve</button>
                  {:else if e.group === 'staged'}
                    <button class="mini" title="Unstage" onclick={(ev) => { ev.stopPropagation(); unstage(targets(e)) }}>－</button>
                  {:else}
                    <button class="mini" title="Rollback" onclick={(ev) => { ev.stopPropagation(); rollback(targets(e)) }}>↺</button>
                    <button class="mini" title="Stage" onclick={(ev) => { ev.stopPropagation(); stage(targets(e)) }}>＋</button>
                  {/if}
                </span>
              </div>
              {/if}
            {/each}
            {#if shown[g].length < rows[g].length}
              <div class="more row dim small">
                {(rows[g].length - shown[g].length).toLocaleString()} more rows not shown.
                <button class="flat small" onclick={() => (showAllRows[g] = true)}>Show all</button>
              </div>
            {/if}
          {/if}
        {/if}
      {/each}
    </div>

    <div class="splitter h" use:splitter={box.drag}></div>

    <div class="commitbox" style="height:{box.size}px">
      <textarea
        bind:value={message}
        onkeydown={onMsgKey}
        placeholder={app.status?.state.kind === 'merging' ? 'Merge commit message (leave empty for the default)' : 'Commit message'}
        spellcheck="true"
      ></textarea>
      <div class="row opts">
        <label class="row"><input type="checkbox" bind:checked={amend} onchange={onAmend} /> Amend</label>
        <label class="row"><input type="checkbox" bind:checked={signoff} /> Sign-off</label>
        <span class="grow"></span>
        <span class="dim small">{groups.staged.length} staged</span>
      </div>
      <div class="row">
        <button class="primary grow" disabled={!!app.busy} onclick={() => commit(false)} title="{modLabel}Enter">{amend ? 'Amend Commit' : 'Commit'}</button>
        <button disabled={!!app.busy} onclick={() => commit(true)} title="{modLabel}Shift+Enter">{amend ? 'Amend' : 'Commit'} and Push…</button>
      </div>
    </div>
  </div>

  <div class="splitter" use:splitter={left.drag}></div>

  <div class="right">
    <DiffView
      {diff}
      mode={selectedEntry?.group === 'staged' ? 'staged' : selectedEntry?.group === 'changes' || selectedEntry?.group === 'untracked' ? 'unstaged' : 'readonly'}
      title={selectedEntry ? `${selectedEntry.f.path}  ·  ${selectedEntry.group === 'staged' ? 'Staged (HEAD ↔ Index)' : selectedEntry.group === 'untracked' ? 'Untracked' : selectedEntry.group === 'conflicts' ? 'Conflict' : 'Unstaged (Index ↔ Working tree)'}` : ''}
      onApply={applyLines}
      blameSides={blameSides(selectedEntry)}
    />
  </div>
</div>

<style>
  .more {
    gap: 8px;
    padding: 4px 24px;
  }
  .commitview {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .left {
    display: flex;
    flex-direction: column;
    flex: none;
    min-width: 0;
    background: var(--panel);
  }
  .right {
    flex: 1;
    min-width: 0;
  }
  .files {
    flex: 1;
    overflow-y: auto;
    outline: none;
    min-height: 0;
  }
  .toolbar {
    padding: 4px 6px;
    border-bottom: 1px solid var(--border);
    gap: 2px;
    position: sticky;
    top: 0;
    background: var(--panel);
    z-index: 1;
  }
  .toolbar .icon {
    font-size: 12px;
  }
  .small {
    font-size: 11.5px;
  }
  .group-head {
    padding: 5px 8px 3px;
    font-weight: 600;
    font-size: 12px;
    cursor: pointer;
  }
  .group-head:hover {
    background: var(--hover);
  }
  .group-head.conflict {
    color: var(--danger);
  }
  .caret {
    width: 10px;
    color: var(--fg3);
  }
  .group-head .icon {
    padding: 0 6px;
  }
  .file {
    padding: 2px 8px 2px 24px;
    gap: 6px;
    height: 24px;
    white-space: nowrap;
  }
  .file:hover {
    background: var(--hover);
  }
  .file.sel {
    background: var(--sel-inactive);
  }
  .files:focus-within .file.sel {
    background: var(--sel);
  }
  .fname {
    flex: none;
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dir {
    font-size: 11.5px;
  }
  .acts {
    display: none;
    gap: 2px;
  }
  .file:hover .acts,
  .dir-row:hover .acts {
    display: flex;
  }
  .dir-row {
    padding-right: 8px;
    gap: 4px;
    height: 24px;
    white-space: nowrap;
    cursor: pointer;
  }
  .dir-row:hover {
    background: var(--hover);
  }
  .toolbar .icon.on {
    background: var(--sel);
  }
  .mini {
    padding: 0 6px;
    font-size: 11px;
    line-height: 17px;
  }
  .commitbox {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    flex: none;
  }
  .commitbox textarea {
    flex: 1;
    min-height: 40px;
  }
  .opts {
    gap: 12px;
    font-size: 12px;
  }
  .opts label {
    gap: 4px;
  }
</style>
