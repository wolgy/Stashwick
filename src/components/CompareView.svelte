<script lang="ts">
  import Icon from './Icon.svelte'
  import { untrack } from 'svelte'
  import {
    api,
    type ChangedFile,
    type Commit,
    type CompareCommits,
    type CompareFiles,
    type CompareMode,
    type FileDiff,
    noteDiff,
  } from '../lib/api'
  import { app, overlayOpen, showMenu, closeTab, toast, type CompareTarget } from '../lib/store.svelte'
  import { viewedKey, loadViewed, saveViewed } from '../lib/viewed'
  import { showInLog, showHistory, annotate } from '../lib/actions'
  import { reviewWorktree } from '../lib/worktreeActions'
  import { copyPathMenu, openInEditorItem } from '../lib/menus'
  import { splitter, copyText, splitRemote, short, fmtDate, revLabel, isTyping } from '../lib/ui'
  import { fileLabel } from '../lib/paths'
  import { resizable } from '../lib/resizable.svelte'
  import { counted, t } from '../lib/i18n'
  import { newest } from '../lib/newest'
  import DiffView from './DiffView.svelte'
  import ChangedFiles from './ChangedFiles.svelte'
  import RefPicker from './RefPicker.svelte'

  // The Compare tab: A ↔ B from app.compare (see openCompare). Read-only. Files can be marked as
  // viewed (Review Changes): n / p open the next / previous file not viewed yet, v toggles the mark.

  const left = resizable('compare.left', 400, 260, 900)
  const top = resizable('compare.commits', 220, 70, 800, { axis: 'y' })

  let commits = $state.raw<CompareCommits | null>(null)
  let files = $state.raw<CompareFiles | null>(null)
  let commitsError = $state<string | null>(null)
  let filesError = $state<string | null>(null)
  let loading = $state(false)
  let tab = $state<'b' | 'a'>('b')
  let file = $state<ChangedFile | null>(null)
  let diff = $state.raw<FileDiff | null>(null) // only replaced; large diffs would be proxied line by line

  const cmp = $derived(app.compare)

  // ───── loading ─────
  const listLoad = newest()
  let shown = ''
  let loadedAt = 0
  const keyOf = (c: CompareTarget) => `${c.repo}\0${c.a}\0${c.b}\0${c.mode}`
  $effect(() => {
    const c = app.compare
    if (!c) return
    c.repo
    c.a
    c.b
    c.mode
    // branch names may now point elsewhere; the working tree changes when files do
    app.refsToken
    if (c.b === null) app.treeToken
    // the same comparison again at most once a second (against the working tree it runs several
    // git calls, and an editor or agent may save files many times a second)
    const next = { ...c }
    const wait = keyOf(next) === shown ? Math.max(0, loadedAt + 1000 - Date.now()) : 0
    const timer = setTimeout(() => {
      loadedAt = Date.now()
      load(next)
    }, wait)
    return () => clearTimeout(timer)
  })

  async function load(c: CompareTarget) {
    const key = keyOf(c)
    const fresh = key !== shown
    const isNewest = listLoad.begin()
    if (fresh) {
      shown = key
      loading = true
    }
    const [cr, fr] = await Promise.allSettled([api.compareCommits(c.repo, c.a, c.b), api.compareFiles(c.repo, c.a, c.b, c.mode)])
    if (!isNewest()) return
    loading = false
    commits = cr.status === 'fulfilled' ? cr.value : null
    commitsError = cr.status === 'rejected' ? String(cr.reason) : null
    files = fr.status === 'fulfilled' ? fr.value : null
    filesError = fr.status === 'rejected' ? String(fr.reason) : null
    if (fresh && commits && !commits.onlyB.length && commits.onlyA.length) tab = 'a'
    else if (fresh) tab = 'b'
    // keep the open file if it is still part of the comparison
    const same = file && files?.files.find((f) => f.path === file!.path)
    // a reload with the file's content unchanged (its fingerprint covers both sides) keeps its diff
    if (same && !fresh && diff && same.fingerprint && same.fingerprint === file!.fingerprint) file = same
    else if (same) openFile(same, !fresh)
    else {
      file = null
      diff = null
    }
  }

  const diffLoad = newest()
  async function openFile(f: ChangedFile, quiet = false) {
    const c = app.compare
    const fs = files
    if (!c || !fs) return
    if (!quiet || file?.path !== f.path) diff = null
    file = f
    await diffLoad.run(
      // the sides the list was made from, so the diff matches it even if refs moved
      api.compareFileDiff(c.repo, fs.base, fs.b, f.path, f.origPath, app.config.settings.ignoreWhitespace),
      (d) => (diff = d),
      (e) => (diff = noteDiff(String(e))),
    )
  }

  // Ignore Whitespace was switched: the file shown is read again
  $effect(() => {
    app.config.settings.ignoreWhitespace
    untrack(() => file && openFile(file, true))
  })

  // ───── header ─────
  function setMode(m: CompareMode) {
    if (app.compare) app.compare.mode = m
  }
  function swap() {
    const c = app.compare
    if (!c || c.b === null) return
    ;[c.a, c.b] = [c.b, c.a]
  }

  const aName = $derived(cmp ? revLabel(cmp.a) : '')
  // the commits of the working tree are HEAD's
  const bName = $derived(cmp ? (cmp.b === null ? 'HEAD' : revLabel(cmp.b)) : '')
  const identical = $derived(!!cmp && cmp.b !== null && !!commits && commits.a === commits.b)
  const notes = $derived.by(() => {
    const n: string[] = []
    if (ownBase) n.push(ownBase)
    if (identical) n.push(t('compare.sameCommit', { a: aName, b: bName, hash: short(commits!.a) }))
    if (files?.note) n.push(files.note)
    if (
      !identical &&
      cmp?.mode === 'merge-base' &&
      files?.mode === 'merge-base' &&
      commits &&
      !commits.onlyB.length &&
      commits.onlyA.length &&
      cmp.b !== null
    )
      n.push(t('compare.alreadyContained', { a: aName, b: bName }))
    return n
  })
  const filesTitle = $derived(
    !files
      ? t('compare.changedFiles')
      : files.mode === 'merge-base'
        ? t('compare.changesSinceMergeBase', { hash: short(files.base) })
        : t('compare.changedFilesDirect'),
  )

  // ───── commits ─────
  const list = $derived((tab === 'b' ? commits?.onlyB : commits?.onlyA) ?? [])
  const more = $derived(!!commits && (tab === 'b' ? commits.moreB : commits.moreA))
  const count = (v: Commit[] | undefined, more: boolean | undefined) => (v ? `${v.length}${more ? '+' : ''}` : '…')

  function commitMenu(c: Commit, e: MouseEvent) {
    showMenu(e, [
      { label: t('compare.showInLog'), action: () => showInLog(c.hash) },
      '-',
      { label: t('compare.copyRevisionNumber'), action: () => copyText(c.hash) },
      { label: t('compare.copySubject'), action: () => copyText(c.subject) },
    ])
  }

  // ───── viewed marks (see loadViewed) ─────
  let changesList = $state<ChangedFiles>()
  const vKey = $derived(cmp ? viewedKey(cmp.repo, cmp.a, cmp.b) : '')
  let marks = $state.raw<Record<string, string>>({})
  $effect(() => {
    const k = vKey
    untrack(() => (marks = k ? loadViewed(k) : {}))
  })
  // a mark counts while the file's change is still the one that was marked
  const viewed = $derived(
    new Set((files?.files ?? []).filter((f) => f.fingerprint !== undefined && marks[f.path] === f.fingerprint).map((f) => f.path)),
  )
  function setViewed(f: ChangedFile, on: boolean) {
    const c = app.compare
    if (!c || !files) return
    const next: Record<string, string> = {}
    for (const x of files.files) if (viewed.has(x.path)) next[x.path] = x.fingerprint ?? ''
    if (on) next[f.path] = f.fingerprint ?? ''
    else delete next[f.path]
    marks = next
    saveViewed(viewedKey(c.repo, c.a, c.b), c.repo, next)
  }
  function onKey(e: KeyboardEvent) {
    if (app.view !== 'compare' || overlayOpen()) return
    if (e.metaKey || e.ctrlKey || e.altKey) return
    if (isTyping(e.target as Element | null)) return
    const k = e.key.toLowerCase()
    if (k === 'n' || k === 'p') {
      e.preventDefault()
      if (!changesList?.step(k === 'n' ? 1 : -1, true) && files?.files.length)
        toast(
          'info',
          viewed.size === files.files.length
            ? t('compare.allViewed')
            : k === 'n'
              ? t('compare.noUnviewedAfter')
              : t('compare.noUnviewedBefore'),
        )
    } else if (k === 'v' && file) {
      e.preventDefault()
      setViewed(file, !viewed.has(file.path))
    }
  }

  // the branch checked out here is A itself (or A is its remote counterpart): only its own new work shows
  const ownBase = $derived.by(() => {
    const br = app.status?.branch
    if (!cmp || cmp.b !== null || !br) return null
    const remote = app.branches.find((b) => b.kind === 'remote' && b.name === cmp.a)
    const local = remote ? splitRemote(remote).branch : cmp.a
    if (local !== br) return null
    return remote ? t('compare.ownBaseRemote', { branch: br, remote: cmp.a }) : t('compare.ownBaseLocal', { branch: br })
  })

  // ───── files ─────
  function annotateFile(f: ChangedFile) {
    // B's version of the file: at B's commit, or the working tree
    if (files && f.status !== 'D') annotate(f.path, files.b)
  }
  function fileMenu(f: ChangedFile, e: MouseEvent) {
    showMenu(e, [
      { label: t('compare.showDiff'), action: () => openFile(f) },
      {
        label: files?.b ? t('compare.annotateAt', { rev: revLabel(cmp?.b ?? files.b) }) : t('compare.annotate'),
        disabled: f.status === 'D',
        action: () => annotateFile(f),
      },
      { label: t('compare.showHistory'), disabled: f.status === '?', action: () => showHistory(f.path) },
      openInEditorItem(f.path, cmp?.repo),
      '-',
      copyPathMenu([f.path]),
    ])
  }
</script>

<svelte:window onkeydown={onKey} />

{#if cmp}
  <div class="compare">
    <div class="bar row">
      <RefPicker prefix="A" value={cmp.a} onPick={(v) => v !== null && app.compare && (app.compare.a = v)} />
      <button
        class="flat"
        onclick={swap}
        disabled={cmp.b === null}
        title={cmp.b === null ? t('compare.workingTreeOnlyB') : t('compare.swap')}
      >
        <Icon name="swap" />
      </button>
      <RefPicker prefix="B" value={cmp.b} worktree onPick={(v) => app.compare && (app.compare.b = v)} />
      <div class="seg">
        <button class:on={cmp.mode === 'merge-base'} onclick={() => setMode('merge-base')} title={t('compare.mergeBaseModeTitle')}>
          {t('compare.mergeBaseMode')}
        </button>
        <button class:on={cmp.mode === 'direct'} onclick={() => setMode('direct')} title={t('compare.directModeTitle')}>
          {t('compare.directMode')}
        </button>
      </div>
      <span class="grow"></span>
      {#if loading}<span class="dim small">{t('compare.comparing')}</span>{/if}
      {#if files?.mergeBase && files.mode === 'merge-base'}
        <span class="dim small" title={t('compare.mergeBaseTitle', { hash: files.mergeBase })}>
          {t('compare.mergeBase')} <span class="mono">{short(files.mergeBase)}</span>
        </span>
      {/if}
      <button class="flat" onclick={() => reviewWorktree(cmp.repo)} title={t('compare.reviewTitle')}>{t('compare.review')}</button>
      <button class="flat" onclick={() => closeTab('compare')} title={t('common.close')}><Icon name="close" /></button>
    </div>
    {#each notes as n}<div class="note">{n}</div>{/each}

    <div class="body">
      <div class="left" style="width:{left.size}px">
        <div class="commits" style="height:{top.size}px">
          <div class="ctabs row">
            <button
              class:on={tab === 'b'}
              onclick={() => (tab = 'b')}
              title={t('compare.commitsOnlyInTitle', { inRef: bName, notRef: aName })}
            >
              <span class="ellipsis">{t('compare.commitsOnlyIn', { inRef: bName, notRef: aName })}</span>
              <span class="badge">{count(commits?.onlyB, commits?.moreB)}</span>
            </button>
            <button
              class:on={tab === 'a'}
              onclick={() => (tab = 'a')}
              title={t('compare.commitsOnlyInTitle', { inRef: aName, notRef: bName })}
            >
              <span class="ellipsis">{t('compare.commitsOnlyIn', { inRef: aName, notRef: bName })}</span>
              <span class="badge">{count(commits?.onlyA, commits?.moreA)}</span>
            </button>
          </div>
          <div class="clist">
            {#if commitsError}
              <div class="empty">{commitsError}</div>
            {:else if commits && !list.length}
              <div class="empty">{t('compare.noCommits')}</div>
            {/if}
            {#each list as c (c.hash)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <div
                class="crow row"
                onclick={() => showInLog(c.hash)}
                oncontextmenu={(e) => commitMenu(c, e)}
                title={`${c.subject}\n${short(c.hash)} · ${c.author} · ${fmtDate(c.time)}\n\n${t('compare.clickToShowInLog')}`}
              >
                <span class="subject ellipsis grow" class:dim={c.parents.length > 1}>{c.subject}</span>
                {#each c.refs.slice(0, 2) as r}<span class="ref {r.kind}" class:current={r.current}>{r.name}</span>{/each}
                <span class="muted ellipsis author">{c.author}</span>
                <span class="muted date">{fmtDate(c.time)}</span>
                <span class="mono dim">{short(c.hash)}</span>
              </div>
            {/each}
            {#if more}<div class="dim small pad">{t('compare.onlyNewest', counted(list.length))}</div>{/if}
          </div>
        </div>
        <div class="splitter h" use:splitter={top.drag}></div>
        <div class="files">
          {#if filesError}
            <div class="empty">{filesError}</div>
          {:else}
            <ChangedFiles
              bind:this={changesList}
              files={files?.files ?? []}
              {viewed}
              onViewed={setViewed}
              selected={file?.path ?? null}
              onOpen={(f) => openFile(f)}
              onMenu={fileMenu}
              title={filesTitle}
              empty={files
                ? identical
                  ? t('compare.sameCommitEmpty')
                  : t('compare.noDifferences')
                : loading
                  ? t('compare.comparing')
                  : ''}
            />
          {/if}
        </div>
      </div>
      <div class="splitter" use:splitter={left.drag}></div>
      <div class="right">
        <DiffView
          {diff}
          mode="readonly"
          title={file ? fileLabel(file) : ''}
          path={file?.path}
          canIgnoreSpace
          blameSides={file && files && cmp
            ? {
                old:
                  file.status === 'A' || file.status === '?' ? null : { repo: cmp.repo, path: file.origPath ?? file.path, rev: files.base },
                new: file.status === 'D' ? null : { repo: cmp.repo, path: file.path, rev: files.b },
              }
            : undefined}
          editFile={file && cmp ? { repo: cmp.repo, path: file.path } : null}
        />
      </div>
    </div>
  </div>
{/if}

<style>
  .compare {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--bg2);
  }
  .bar {
    gap: 6px;
    padding: 4px 8px;
    min-height: 36px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
  }
  .seg {
    display: flex;
    margin-left: 8px;
  }
  .seg button {
    border-radius: 0;
    padding: 2px 8px;
    font-size: 12px;
  }
  .seg button:first-child {
    border-radius: 4px 0 0 4px;
  }
  .seg button:last-child {
    border-radius: 0 4px 4px 0;
    border-left: none;
  }
  .seg button.on {
    background: var(--sel);
  }
  .small {
    font-size: 11.5px;
  }
  .note {
    padding: 5px 12px;
    font-size: 12px;
    color: var(--fg2);
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .left {
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--panel);
  }
  .commits {
    flex: none;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .ctabs {
    gap: 2px;
    padding: 4px 6px;
    border-bottom: 1px solid var(--border);
  }
  .ctabs button {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    max-width: 50%;
    background: none;
    border-color: transparent;
    padding: 2px 8px;
    font-size: 12px;
  }
  .ctabs button:hover {
    background: var(--hover);
  }
  .ctabs button.on {
    background: var(--sel);
  }
  .clist {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .crow {
    height: 22px;
    padding: 0 8px;
    gap: 6px;
    cursor: pointer;
    white-space: nowrap;
    font-size: 12.5px;
  }
  .crow:hover {
    background: var(--hover);
  }
  .crow .ref {
    flex: none;
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .author {
    flex: none;
    max-width: 90px;
  }
  .date {
    flex: none;
    font-size: 11.5px;
  }
  .pad {
    padding: 6px 10px;
  }
  .files {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .right {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
</style>
