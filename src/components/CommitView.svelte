<script lang="ts">
  import Icon from './Icon.svelte'
  import Caret from './Caret.svelte'
  import FolderLabel, { FOLDER_INDENT } from './FolderLabel.svelte'
  import { untrack } from 'svelte'
  import { api, noteDiff, type FileDiff, type FileStatus } from '../lib/api'
  import { workingFileSides } from '../lib/blameSides'
  import {
    app,
    op,
    repo,
    confirm,
    toast,
    showMenu,
    openInEditor,
    refreshStatus,
    toggleGroupByDir,
    type MenuItem,
  } from '../lib/store.svelte'
  import { addToGitignore, annotate, showHistory, acceptSide, commitChanges } from '../lib/actions'
  import { copyPathMenu } from '../lib/menus'
  import { splitter, statusLetter, statusClass, mod, modLabel, maybeChanged } from '../lib/ui'
  import { splitPath, fileLabel } from '../lib/paths'
  import { clickSelection, clickKind } from '../lib/selection'
  import { fileTree, inDir, type TreeRow } from '../lib/filetree'
  import { resizable } from '../lib/resizable.svelte'
  import DiffView from './DiffView.svelte'
  import { commitBoxFocusWanted, commitBoxFocusTaken } from '../lib/focus.svelte'
  import { counted, t } from '../lib/i18n'
  import { newest } from '../lib/newest'

  type Group = 'conflicts' | 'staged' | 'changes' | 'untracked'
  interface Entry {
    group: Group
    f: FileStatus
    code: string
  }

  // the diff keeps room for its buttons
  const left = resizable('commit.left', 380, 260, 900, { leave: 330 })
  // the splitter is above the commit box: dragging up grows it
  const box = resizable('commit.box', 170, 110, 500, { leave: 160, axis: 'y', invert: true })

  let selectedKey = $state<string | null>(null)
  let multi = $state(new Set<string>())
  let anchor: string | null = null
  /** the file `diff` is of: the selection is ahead of it while the next diff loads */
  let diffPath = $state('')
  let diff = $state.raw<FileDiff | null>(null) // only replaced; large diffs would be proxied line by line
  let collapsed = $state<Record<string, boolean>>({})
  let collapsedDirs = $state<Record<string, boolean>>({})

  const drafts: Record<string, string> = {}
  let message = $state('')
  let amend = $state(false)
  let signoff = $state(false)
  let lastRepo: string | null = null
  let messageBox = $state<HTMLTextAreaElement>()
  $effect(() => {
    if (!messageBox || !commitBoxFocusWanted()) return
    messageBox.focus()
    commitBoxFocusTaken()
  })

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
        ? fileTree(
            groups[g],
            (e) => e.f.path,
            (k) => !!collapsedDirs[k],
            `${g}\u0000`,
          )
        : groups[g].map((e) => ({ kind: 'file' as const, key: entryKey(e), item: e, depth: 0 }))
    }
    return r
  })
  // rows rendered per group until "Show all": a new untracked folder can bring tens of thousands
  const ROW_LIMIT = 2000
  let showAllRows = $state<Partial<Record<Group, boolean>>>({})
  const shown = $derived(
    Object.fromEntries((Object.keys(rows) as Group[]).map((g) => [g, showAllRows[g] ? rows[g] : rows[g].slice(0, ROW_LIMIT)])) as Record<
      Group,
      TreeRow<Entry>[]
    >,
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
  const diffLoad = newest()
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
    const ignoreSpace = app.config.settings.ignoreWhitespace
    const key = `${r}\0${entryKey(e)}\0${e.f.index}${e.f.worktree}\0${e.f.origPath ?? ''}\0${ignoreSpace}`
    // `diff` untracked: this sets it, and would run again for its own answer (a conflict's note without end)
    if (
      key === diffKey &&
      untrack(() => diff) &&
      !maybeChanged(
        untrack(() => app.statusFiles),
        e.f.path,
        e.f.origPath,
      )
    )
      return
    diffKey = key
    if (e.group === 'conflicts') {
      diff = noteDiff(t('commit.conflictNote'))
      return
    }
    diffLoad.run(
      api.fileDiff(
        r,
        e.f.path,
        e.f.origPath,
        e.group === 'staged',
        e.group === 'untracked',
        untrack(() => diff?.fingerprint) || null,
        ignoreSpace,
      ),
      (d) => {
        diffPath = e.f.path
        // skip identical reloads (background polling) so the view doesn't flicker
        const same = diff && d.fingerprint === diff.fingerprint && d.hunks.length === diff.hunks.length
        if (same && d.fingerprint && d.ignoresSpace === diff!.ignoresSpace) return
        diff = d
      },
      (err) => (diff = noteDiff(String(err))),
    )
  })

  function click(e: Entry, ev: MouseEvent) {
    const k = entryKey(e)
    const next = clickSelection({ keys: [...multi], anchor }, k, ordered.map(entryKey), clickKind(ev))
    multi = new Set(next.keys)
    anchor = next.anchor
    selectedKey = k
  }

  function targets(e: Entry): Entry[] {
    const k = entryKey(e)
    if (multi.has(k)) return ordered.filter((x) => multi.has(entryKey(x)))
    return [e]
  }

  const pathsOf = (es: Entry[]) => [
    ...new Set(es.flatMap((e) => (e.f.origPath && e.group === 'staged' ? [e.f.path, e.f.origPath] : [e.f.path]))),
  ]

  /** Leave out files whose name isn't valid UTF-8: git can't find them by the name we have. */
  function actionable(es: Entry[]) {
    const bad = es.filter((e) => e.f.badName).length
    if (bad) toast('error', t('commit.badNamesLeftOut', { count: bad }))
    return bad ? es.filter((e) => !e.f.badName) : es
  }

  async function stage(es: Entry[]) {
    es = actionable(es)
    if (!es.length) return
    await op(t('commit.stageFiles', { count: es.length }), (r) => api.stage(r, pathsOf(es)))
  }
  async function unstage(es: Entry[]) {
    es = actionable(es)
    if (!es.length) return
    await op(t('commit.unstageFiles', { count: es.length }), (r) => api.unstage(r, pathsOf(es)))
  }
  async function rollback(es: Entry[]) {
    es = actionable(es)
    if (!es.length) return
    const fs = [...new Map(es.map((e) => [e.f.path, e.f])).values()]
    const deleting = fs.filter((f) => f.untracked || f.index === 'A')
    const msg =
      t('commit.rollbackConfirm', { count: fs.length }) +
      (deleting.length ? `\n\n${t('commit.rollbackDeletesNew', { count: deleting.length })}` : '')
    if (!(await confirm(t('commit.rollbackChangesTitle'), msg, t('commit.rollback'), true, fs.map((f) => f.path).join('\n')))) return
    await op(t('commit.rollback'), (r) => api.rollback(r, fs))
  }

  async function applyLines(action: 'stage' | 'unstage' | 'discard', sel: { hunk: number; line: number }[]) {
    const e = selectedEntry
    if (!e || !diff || !sel.length) return
    // the diff `sel` was made on: if the file changes while the dialog is open, the backend refuses
    const fingerprint = diff.fingerprint
    if (
      action === 'discard' &&
      !(await confirm(t('commit.rollbackLinesTitle'), t('commit.rollbackLinesConfirm', { count: sel.length }), t('commit.rollback'), true))
    )
      return
    const label =
      action === 'stage' ? t('commit.stageLinesOp') : action === 'unstage' ? t('commit.unstageLinesOp') : t('commit.rollbackLinesOp')
    await op(label, (r) => api.applyLines(r, e.f.path, e.f.origPath, action, fingerprint, sel))
  }

  // tracked files only; a file deleted in the working tree or the index is annotated as in HEAD
  const canAnnotate = (e: Entry | null) =>
    !!e && (e.group === 'staged' || e.group === 'changes') && !(e.f.index === 'A' && e.f.worktree === 'D')
  /** the two sides of an entry's diff, for annotating them in the diff view */
  function blameSides(e: Entry | null) {
    const r = repo()
    if (!r || !e || !canAnnotate(e)) return undefined
    return workingFileSides(r, e.f, e.group === 'staged')
  }
  function annotateEntry(e: Entry) {
    annotate(e.f.path, e.f.worktree === 'D' || e.f.index === 'D' ? 'HEAD' : null)
  }

  function menu(e: Entry, ev: MouseEvent) {
    if (!multi.has(entryKey(e))) click(e, ev)
    const ts = targets(e)
    const items: (MenuItem | '-')[] = []
    if (e.group === 'conflicts') {
      const ours = app.status?.state.oursLabel
      const theirs = app.status?.state.theirsLabel
      items.push(
        { label: t('commit.resolveConflict'), action: () => (app.mergeFile = e.f.path) },
        { label: ours ? t('commit.acceptSide', { label: ours }) : t('commit.acceptYours'), action: () => acceptSide(e.f.path, 'ours') },
        {
          label: theirs ? t('commit.acceptSide', { label: theirs }) : t('commit.acceptTheirs'),
          action: () => acceptSide(e.f.path, 'theirs'),
        },
        { label: t('commit.markResolved'), action: () => stage(ts) },
        '-',
      )
    } else {
      const canStage = ts.some((x) => x.group !== 'staged')
      const canUnstage = ts.some((x) => x.group === 'staged')
      if (canStage) items.push({ label: t('commit.stage'), action: () => stage(ts.filter((x) => x.group !== 'staged')) })
      if (canUnstage) items.push({ label: t('commit.unstage'), action: () => unstage(ts.filter((x) => x.group === 'staged')) })
      items.push({ label: t('commit.rollbackMenu'), danger: true, action: () => rollback(ts) }, '-')
      if (e.group === 'untracked') {
        const un = ts.filter((x) => x.group === 'untracked').map((x) => x.f.path)
        items.push({ label: t('commit.addToGitignore'), action: () => addToGitignore(un) }, '-')
      }
    }
    items.push(
      { label: t('commit.openInEditor'), action: () => openInEditor(ts.map((x) => x.f.path)) },
      { label: t('commit.annotateWithBlame'), disabled: !canAnnotate(e), action: () => annotateEntry(e) },
      { label: t('commit.showHistory'), disabled: e.group === 'untracked', action: () => showHistory(e.f.path) },
      copyPathMenu(ts.map((x) => x.f.path)),
    )
    showMenu(ev, items)
  }

  /** `dir`: the folder row that was right-clicked (folder tree), if any */
  function groupMenu(g: Group, ev: MouseEvent, es = groups[g], dir?: string) {
    const items: (MenuItem | '-')[] = []
    if (g === 'staged') items.push({ label: t('commit.unstageAll'), action: () => unstage(es) })
    else if (g !== 'conflicts')
      items.push(
        { label: t('commit.stageAll'), action: () => stage(es) },
        { label: t('commit.rollbackAll'), danger: true, action: () => rollback(es) },
      )
    if (g === 'untracked' && dir !== undefined)
      items.push('-', { label: t('commit.addToGitignore'), action: () => addToGitignore([], [dir]) })
    if (es !== groups[g]) items.push('-', { label: t('commit.openInEditor'), action: () => openInEditor(es.map((e) => e.f.path)) })
    showMenu(ev, items)
  }

  async function onAmend() {
    const r = repo()
    if (!amend || !r) return
    // the last commit is on a protected branch (a remote's main, master or default branch): it can't be
    // amended (committing would be refused too)
    const [branch, last] = await Promise.all([
      api.protectedBranchOf(r, 'HEAD').catch(() => null),
      // no commit yet: nothing to prefill (committing says why it can't amend)
      api.lastMessage(r).catch(() => null),
    ])
    if (!amend || repo() !== r) return
    if (branch) {
      amend = false
      return toast('error', t('be.protect.amend', { branch }))
    }
    if (last !== null && !message.trim()) message = last
  }

  async function commit(andPush = false) {
    const r = repo()
    // offered for "Stage all" when nothing is staged (names git can't be given are left out)
    const unstaged = [...groups.changes, ...groups.untracked].filter((e) => !e.f.badName)
    const done = await commitChanges(message, {
      amend,
      signoff,
      andPush,
      conflicts: groups.conflicts.length,
      staged: groups.staged.length,
      unstaged: pathsOf(unstaged),
    })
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
      if (ts.every((x) => x.group === 'staged')) unstage(ts)
      else stage(ts.filter((x) => x.group !== 'staged'))
    } else if (e.key === 'Enter' && selectedEntry) {
      openEntry(selectedEntry)
    }
  }

  /** A conflict opens in the merge tool, any other file in the editor. */
  function openEntry(e: Entry) {
    if (e.group === 'conflicts') app.mergeFile = e.f.path
    else openInEditor([e.f.path])
  }

  const titles = (g: Group) =>
    ({
      conflicts: t('commit.groupConflicts'),
      staged: t('commit.groupStaged'),
      changes: t('commit.groupChanges'),
      untracked: t('commit.groupUntracked'),
    })[g]
</script>

<div class="commitview">
  <div class="left" style="width:{left.size}px">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="files" tabindex="0" onkeydown={fileKey} role="listbox">
      <div class="toolbar row">
        <button class="icon" title={t('commit.refreshTip')} onclick={refreshStatus}><Icon name="refresh" inline /></button>
        <button
          class="icon"
          title={t('commit.stageAllTip')}
          disabled={!groups.changes.length && !groups.untracked.length}
          onclick={() => stage([...groups.changes, ...groups.untracked])}
        >
          <Icon name="plus" inline />
          {t('commit.stageAll')}
        </button>
        <button class="icon" title={t('commit.unstageAllTip')} disabled={!groups.staged.length} onclick={() => unstage(groups.staged)}>
          <Icon name="minus" inline />
          {t('commit.unstageAll')}
        </button>
        <span class="grow"></span>
        <button
          class="icon"
          class:on={grouped}
          title={grouped ? t('commit.groupedByDirTip') : t('commit.groupByDirTip')}
          onclick={toggleGroupByDir}
        >
          <Icon name="folder" inline />
          {t('commit.folders')}
        </button>
        <span class="dim small ellipsis">{t('common.files', { count: files.length })}</span>
      </div>
      {#if !app.status}
        <div class="empty">{t('common.loading')}</div>
      {:else if !files.length}
        <div class="empty">
          <div>
            <div style="--icon-size:36px"><Icon name="check" /></div>
            {t('commit.workingTreeClean')}
          </div>
        </div>
      {/if}
      {#each ['conflicts', 'staged', 'changes', 'untracked'] as const as g}
        {#if groups[g].length}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div
            class="group-head row"
            class:conflict={g === 'conflicts'}
            onclick={() => (collapsed[g] = !collapsed[g])}
            oncontextmenu={(e) => groupMenu(g, e)}
          >
            <Caret open={!collapsed[g]} />
            <span class="grow">{titles(g)} <span class="dim">{groups[g].length}</span></span>
            {#if g === 'staged'}
              <button
                class="icon"
                title={t('commit.unstageAllTip')}
                onclick={(e) => {
                  e.stopPropagation()
                  unstage(groups.staged)
                }}
              >
                <Icon name="minus" />
              </button>
            {:else if g !== 'conflicts'}
              <button
                class="icon"
                title={t('commit.stageAllTip')}
                onclick={(e) => {
                  e.stopPropagation()
                  stage(groups[g])
                }}
              >
                <Icon name="plus" />
              </button>
            {/if}
          </div>
          {#if !collapsed[g]}
            {#each shown[g] as row (row.key)}
              {#if row.kind === 'dir'}
                <!-- the folder's files only when acted on: computing them per folder row per render costs folders × files -->
                {@const es = () => inDir(groups[g], (x) => x.f.path, row.dir)}
                <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
                <div
                  class="dir-row row"
                  style="padding-left:{24 + row.depth * 16}px"
                  title={row.dir}
                  onclick={() => (collapsedDirs[row.key] = !collapsedDirs[row.key])}
                  oncontextmenu={(ev) => groupMenu(g, ev, es(), row.dir)}
                >
                  <FolderLabel open={!collapsedDirs[row.key]} name={row.name} />
                  <span class="dim small grow">{row.count}</span>
                  <span class="acts">
                    {#if g === 'staged'}
                      <button
                        class="mini"
                        title={t('commit.unstageFolder')}
                        onclick={(ev) => {
                          ev.stopPropagation()
                          unstage(es())
                        }}
                      >
                        <Icon name="minus" />
                      </button>
                    {:else if g !== 'conflicts'}
                      <button
                        class="mini"
                        title={t('commit.rollbackFolder')}
                        onclick={(ev) => {
                          ev.stopPropagation()
                          rollback(es())
                        }}
                      >
                        <Icon name="rollback" />
                      </button>
                      <button
                        class="mini"
                        title={t('commit.stageFolder')}
                        onclick={(ev) => {
                          ev.stopPropagation()
                          stage(es())
                        }}
                      >
                        <Icon name="plus" />
                      </button>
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
                  style="padding-left:{24 + row.depth * 16 + (grouped ? FOLDER_INDENT : 0)}px"
                  class:sel={multi.has(k)}
                  class:focus={selectedKey === k}
                  data-key={k}
                  onclick={(ev) => click(e, ev)}
                  ondblclick={() => openEntry(e)}
                  oncontextmenu={(ev) => menu(e, ev)}
                  title={fileLabel(e.f) + (e.f.badName ? `\n${t('commit.badNameTip')}` : '')}
                >
                  <span class="st st-{cls}">{statusLetter(e.code)}</span>
                  <span class="fname fname-{cls}">{sp.name}</span>
                  <span class="dir dim ellipsis grow">
                    {e.f.origPath && e.group === 'staged' ? `← ${e.f.origPath}` : grouped ? '' : sp.dir}
                  </span>
                  <span class="acts">
                    {#if e.group === 'conflicts'}
                      <button
                        class="mini primary"
                        onclick={(ev) => {
                          ev.stopPropagation()
                          app.mergeFile = e.f.path
                        }}
                      >
                        {t('commit.resolve')}
                      </button>
                    {:else if e.group === 'staged'}
                      <button
                        class="mini"
                        title={t('commit.unstage')}
                        onclick={(ev) => {
                          ev.stopPropagation()
                          unstage(targets(e))
                        }}
                      >
                        <Icon name="minus" />
                      </button>
                    {:else}
                      <button
                        class="mini"
                        title={t('commit.rollback')}
                        onclick={(ev) => {
                          ev.stopPropagation()
                          rollback(targets(e))
                        }}
                      >
                        <Icon name="rollback" />
                      </button>
                      <button
                        class="mini"
                        title={t('commit.stage')}
                        onclick={(ev) => {
                          ev.stopPropagation()
                          stage(targets(e))
                        }}
                      >
                        <Icon name="plus" />
                      </button>
                    {/if}
                  </span>
                </div>
              {/if}
            {/each}
            {#if shown[g].length < rows[g].length}
              <div class="more row dim small">
                {t('commit.moreRowsHidden', counted(rows[g].length - shown[g].length))}
                <button class="flat small" onclick={() => (showAllRows[g] = true)}>{t('commit.showAll')}</button>
              </div>
            {/if}
          {/if}
        {/if}
      {/each}
    </div>

    <div class="splitter h" use:splitter={box.drag}></div>

    <div class="commitbox" style="height:{box.size}px">
      <textarea
        bind:this={messageBox}
        bind:value={message}
        onkeydown={onMsgKey}
        placeholder={app.status?.state.kind === 'merging' ? t('commit.mergeMessagePlaceholder') : t('commit.messagePlaceholder')}
        spellcheck="true"></textarea>
      <div class="row opts">
        <label class="row"><input type="checkbox" bind:checked={amend} onchange={onAmend} /> {t('commit.amend')}</label>
        <label class="row"><input type="checkbox" bind:checked={signoff} /> {t('commit.signoff')}</label>
        <span class="grow"></span>
        <span class="dim small">{t('commit.stagedCount', { count: groups.staged.length })}</span>
      </div>
      <div class="row">
        <button class="primary grow" disabled={!!app.busy} onclick={() => commit(false)} title="{modLabel}Enter">
          {amend ? t('commit.amendCommit') : t('commit.commit')}
        </button>
        <button disabled={!!app.busy} onclick={() => commit(true)} title="{modLabel}Shift+Enter">
          {amend ? t('commit.amendAndPush') : t('commit.commitAndPush')}
        </button>
      </div>
    </div>
  </div>

  <div class="splitter" use:splitter={left.drag}></div>

  <div class="right">
    <DiffView
      {diff}
      mode={selectedEntry?.group === 'staged'
        ? 'staged'
        : selectedEntry?.group === 'changes' || selectedEntry?.group === 'untracked'
          ? 'unstaged'
          : 'readonly'}
      path={diffPath}
      canIgnoreSpace
      title={selectedEntry
        ? `${selectedEntry.f.path}  ·  ${selectedEntry.group === 'staged' ? t('commit.diffStaged') : selectedEntry.group === 'untracked' ? t('commit.diffUntracked') : selectedEntry.group === 'conflicts' ? t('commit.diffConflict') : t('commit.diffUnstaged')}`
        : ''}
      onApply={applyLines}
      blameSides={blameSides(selectedEntry)}
      editFile={selectedEntry && repo() ? { repo: repo()!, path: selectedEntry.f.path } : null}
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
    color: var(--danger-text);
  }
  .group-head .icon {
    --icon-size: 14px;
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
  /* the count: a long folder name gives way to it */
  .dir-row .small {
    min-width: max-content;
  }
  .dir-row:hover {
    background: var(--hover);
  }
  .toolbar .icon.on {
    background: var(--sel);
  }
  .mini {
    display: inline-flex;
    align-items: center;
    padding: 0 6px;
    font-size: 11px;
    line-height: 17px;
    --icon-size: 14px;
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
