<script lang="ts">
  import { untrack } from 'svelte'
  import { api, INDEX_REV, type Blame, type BlameLine, type FileDiff, type DiffLine } from '../lib/api'
  import type { Gap } from '../lib/bindings/Gap'
  import type { ImageSide } from '../lib/bindings/ImageSide'
  import { showInLog } from '../lib/actions'
  import { app, openInEditor, saveConfig } from '../lib/store.svelte'
  import { flagStore, short, fmtDate, fmtSize } from '../lib/ui'
  import { counted, t } from '../lib/i18n'
  import { blameDate, blameShades } from '../lib/blame'
  import { decorateHunk, type LineDeco } from '../lib/inlineDiff'
  import { colorDiff, grammarOf, grammarReady, loadGrammar, paint, type Piece, type Run } from '../lib/highlight'
  import { newest } from '../lib/newest'

  type Mode = 'unstaged' | 'staged' | 'readonly'
  type Action = 'stage' | 'unstage' | 'discard'
  type Side = 'old' | 'new'
  let {
    diff,
    mode = 'readonly',
    title = '',
    path = '',
    canIgnoreSpace = false,
    onApply,
    blameSides,
    editFile,
  }: {
    diff: FileDiff | null
    mode?: Mode
    title?: string
    /** the file's path: its name says which language it is coloured as */
    path?: string
    /** the diff is loaded with the `ignoreWhitespace` setting, which this view then switches */
    canIgnoreSpace?: boolean
    onApply?: (action: Action, sel: { hunk: number; line: number }[]) => void
    /**
     * the files on the two sides of the diff, for its Annotate button (git blame of each side, shown
     * beside its lines); rev null = the working tree, INDEX_REV = the index; null = no such side
     */
    blameSides?: { old: BlameSide | null; new: BlameSide | null }
    /** the working-tree file for the Open in Editor button (path relative to `repo`); none = no button */
    editFile?: { repo: string; path: string } | null
  } = $props()
  type BlameSide = { repo: string; path: string; rev: string | null }

  // ───── Open in Editor ─────
  /** whether editFile is in the working tree (a file of a past commit may be gone) */
  let editable = $state(false)
  const editCheck = newest()
  /** the file last checked, and with its content (diff fingerprint) */
  let checkedFile = ''
  let checkedKey = ''
  /** Check editFile; the newest check wins. */
  async function checkEditFile() {
    const f = editFile
    const isNewest = editCheck.begin()
    const there = f ? await api.pathExists(f.repo, f.path).catch(() => false) : false
    if (isNewest()) editable = there
    return there
  }
  $effect(() => {
    // again when the content changes (the working tree did), not for each new but equal prop object
    const file = editFile ? `${editFile.repo}\u0000${editFile.path}` : ''
    const key = `${file}\u0000${diff?.fingerprint ?? ''}`
    if (key === checkedKey) return
    // another file's answer must not stand for this one; the same file keeps it while checking again
    if (file !== checkedFile) editable = false
    checkedFile = file
    checkedKey = key
    untrack(checkEditFile)
  })
  /** A read-only diff doesn't change with the working tree, so the file is checked again here. */
  async function openEditFile() {
    const f = editFile
    if (f && (await checkEditFile())) openInEditor([f.path], f.repo)
  }

  // ───── syntax colours (see highlight.ts) ─────
  const grammar = $derived(app.config.settings.syntaxColors ? grammarOf(path) : null)
  /** counts the grammars loaded: a diff shown before its own was there is coloured then */
  let grammarsLoaded = $state(0)
  $effect(() => {
    if (grammar && !grammarReady(grammar))
      loadGrammar(grammar)
        .then(() => grammarsLoaded++)
        .catch((e) => console.error('syntax colours:', e))
  })
  const colors = $derived.by(() => {
    grammarsLoaded
    return diff && grammar && grammarReady(grammar) ? colorDiff(diff, grammar) : null
  })

  // ───── ignore whitespace ─────
  /** the diff shown leaves out lines that differ only in whitespace */
  const ignoring = $derived(!!diff?.ignoresSpace)
  /** why a diff has no hunks, from git's header lines */
  function noHunksText(header: string[]) {
    const has = (start: string) => header.some((h) => h.startsWith(start))
    const whole = has('new file') || has('deleted file') // an empty file
    // git names the two contents (`index a..b`) when they differ, or prints nothing at all
    const spaces = ignoring && !whole && (!header.length || has('index '))
    const parts = [
      has('old mode') && t('diff.modeChanged'),
      spaces ? t('diff.onlyWhitespace') : has('rename from') && t('diff.renamedNoChanges'),
    ]
    return parts.filter(Boolean).join(' · ') || t('diff.noContentChanges')
  }
  function toggleIgnoring() {
    app.config.settings.ignoreWhitespace = !app.config.settings.ignoreWhitespace
    saveConfig()
  }

  // ───── annotations (git blame of each side) ─────
  let annotating = $state(false)
  /** a side's blame: its commits as shown, and per line (line number - 1) which commit */
  type SideAnn = { commits: { label: string; tip: string; shade: string; hash: string | null }[]; lines: BlameLine[] }
  let ann = $state.raw<Record<Side, SideAnn | null>>({ old: null, new: null })
  let annNotes = $state.raw<Record<Side, string | null>>({ old: null, new: null })
  const annNote = $derived(annNotes.old ?? annNotes.new)
  const setSide = <T,>(rec: Record<Side, T>, side: Side, v: T) => ({ ...rec, [side]: v })

  // a working tree or index side changes with the diff; a file at a revision never does
  const live = (s: BlameSide) => s.rev === null || s.rev === INDEX_REV
  /** Blame one side whenever its file (or a live side's content) changes, in its own slot so the
   * two sides and the Annotate tab do not cancel each other. */
  function annotateSide(side: Side) {
    const blameLoad = newest()
    let lastKey = ''
    $effect(() => {
      const s = annotating ? blameSides?.[side] : null
      const file = s ? `${s.repo}\u0000${s.path}\u0000${s.rev}\u0000` : ''
      const key = s && live(s) ? file + (diff?.fingerprint ?? '') : file
      if (key === lastKey) return
      // another file's annotations must not stand beside these lines
      const sameFile = !!file && lastKey.startsWith(file)
      lastKey = key
      untrack(() => {
        if (!sameFile) ann = setSide(ann, side, null)
        annNotes = setSide(annNotes, side, s ? t('diff.annotating') : null)
      })
      if (!s) {
        // the side shows no file now: the blame of the one before must not land on it
        blameLoad.cancel()
        return
      }
      blameLoad.run(
        api.blame(s.repo, s.path, s.rev, `diff-${side}`),
        (b) => {
          ann = setSide(
            untrack(() => ann),
            side,
            sideAnn(b),
          )
          annNotes = setSide(
            untrack(() => annNotes),
            side,
            b.note ?? (b.truncated ? t('diff.annotatedInPart') : null),
          )
        },
        (e) => {
          ann = setSide(
            untrack(() => ann),
            side,
            null,
          )
          annNotes = setSide(
            untrack(() => annNotes),
            side,
            String(e),
          )
        },
      )
    })
  }
  annotateSide('old')
  annotateSide('new')

  function sideAnn(b: Blame): SideAnn {
    const shades = blameShades(b.commits)
    const commits = b.commits.map((c, i) =>
      c.uncommitted
        ? { label: t('diff.notCommittedYet'), tip: t('diff.notCommittedYet'), shade: shades[i], hash: null }
        : {
            label: `${blameDate(c.time)} ${c.author}`,
            tip: `${c.hash}\n${c.author} <${c.email}>\n${fmtDate(c.time)}\n\n${c.summary}\n\n${t('diff.doubleClickToShow', { hash: short(c.hash) })}`,
            shade: shades[i],
            hash: c.hash,
          },
    )
    return { commits, lines: b.lines }
  }

  const sbsStore = flagStore('sbs', true)
  let sideBySide = $state(sbsStore.get())
  const foldStore = flagStore('foldUnchanged', true)
  /** fold the unchanged lines between hunks (false = the whole file) */
  let fold = $state(foldStore.get())
  /** gaps unfolded one by one while folding is on */
  let opened = $state(new Set<number>())
  let selected = $state(new Set<string>())
  let lastClicked: string | null = null

  // reset the selection only when the file or its content really changes
  const identity = $derived(`${title}\u0000${diff?.fingerprint ?? ''}`)
  $effect(() => {
    identity
    selected = new Set()
    lastClicked = null
    drag = null
    showAll = false
    opened = new Set()
  })

  /** A fold of this many lines or fewer saves no space, so short gaps are always shown. */
  const MIN_FOLD = 3
  const gapOpen = (k: number, g: Gap) => !fold || opened.has(k) || g.lines.length <= MIN_FOLD

  // Rendering is the bottleneck for huge diffs (one <tr> per line), so cap the rows shown until
  // asked, in file order: caps[hi] = rows of hunk hi to render; gaps[k] (the unchanged lines
  // before hunk k, the last after the last hunk) = 'fold', how many of its lines to render, or
  // null when nothing of it is drawn.
  const RENDER_LIMIT = 3000
  let showAll = $state(false)
  const drawn = $derived.by(() => {
    let budget = showAll ? Infinity : RENDER_LIMIT
    let hidden = 0
    const take = (n: number) => {
      const took = Math.min(n, budget)
      budget -= took
      hidden += n - took
      return took
    }
    const hunks = diff?.hunks ?? []
    const caps: number[] = []
    const gaps: (number | 'fold' | null)[] = []
    for (let k = 0; k <= hunks.length; k++) {
      const g = diff?.gaps?.[k]
      if (!g?.lines.length) gaps.push(null)
      else if (!gapOpen(k, g)) gaps.push(budget ? 'fold' : null)
      else gaps.push(take(g.lines.length) || null)
      if (k < hunks.length) caps.push(take(hunks[k].lines.length))
    }
    return { caps, gaps, hidden }
  })

  // modified blocks and changed words, only for hunks that are drawn; opening a fold changes
  // `drawn` but rarely a hunk's cap, so the hunks are decorated again only when one does
  const capsKey = $derived(drawn.caps.join())
  const decorated = $derived.by(() => {
    capsKey
    const caps = untrack(() => drawn.caps)
    return (diff?.hunks ?? []).map((h, hi) => decorateHunk(h.lines, caps[hi]))
  })
  const lineClass = (d: LineDeco | undefined) => (d?.kind ? `${d.kind}-l` : '')

  const key = (h: number, l: number) => `${h}:${l}`
  const isChange = (l: DiffLine) => l.kind === '+' || l.kind === '-'
  const changeKeys = $derived((diff?.hunks ?? []).flatMap((h, hi) => h.lines.flatMap((l, li) => (isChange(l) ? [key(hi, li)] : []))))
  // an untracked file's lines too: staging them marks the file intent-to-add first (backend)
  const stageable = $derived(mode !== 'readonly' && !!onApply)
  // not while whitespace is ignored: these lines aren't those of the diff that would be staged
  const selectable = $derived(stageable && !ignoring)
  const stats = $derived.by(() => {
    let a = 0
    let d = 0
    for (const h of diff?.hunks ?? [])
      for (const l of h.lines) {
        if (l.kind === '+') a++
        else if (l.kind === '-') d++
      }
    return { a, d }
  })

  /** `base` with every changed line from key `from` to key `to` (either way round) selected, or deselected
   * when `on` is false; null when either is not a changed line */
  function setRange(base: Set<string>, from: string, to: string, on: boolean): Set<string> | null {
    const a = changeKeys.indexOf(from)
    const b = changeKeys.indexOf(to)
    if (a < 0 || b < 0) return null
    const next = new Set(base)
    for (const k of changeKeys.slice(Math.min(a, b), Math.max(a, b) + 1)) {
      if (on) next.add(k)
      else next.delete(k)
    }
    return next
  }

  function toggle(h: number, l: number, e: MouseEvent) {
    if (!selectable) return
    const k = key(h, l)
    if (e.shiftKey && lastClicked) {
      selected = setRange(selected, lastClicked, k, !selected.has(k)) ?? selected
    } else {
      const next = new Set(selected)
      if (next.has(k)) next.delete(k)
      else next.add(k)
      selected = next
    }
    lastClicked = k
  }

  /** a drag over line numbers: the line it started on, whether it selects or deselects, and the
   * selection before it (so dragging back shrinks the range again) */
  let drag: { anchor: string; on: boolean; base: Set<string> } | null = null
  let pressedAt = 0
  /** A press on a changed line's number toggles it as a click did, and starts a drag from it. */
  function press(h: number, l: number, e: MouseEvent) {
    if (!selectable || e.button !== 0) return
    e.preventDefault() // no text selection while dragging
    pressedAt = e.timeStamp
    toggle(h, l, e)
    const k = key(h, l)
    drag = e.shiftKey ? null : { anchor: k, on: selected.has(k), base: new Set(selected) }
  }
  /** Dragging onto a changed line's number sets every changed line from the anchor to it. */
  function dragTo(h: number, l: number, e: MouseEvent) {
    if (!drag) return
    if (!(e.buttons & 1)) return void (drag = null) // released outside the window
    const next = setRange(drag.base, drag.anchor, key(h, l), drag.on)
    if (next) selected = next
  }

  /** The handlers of a line-number cell; none when its line can't be selected. */
  const gutHandlers = (at: [number, number] | null, ch: boolean) =>
    ch && at ? { onmousedown: (e: MouseEvent) => press(...at, e), onmouseenter: (e: MouseEvent) => dragTo(...at, e) } : {}

  function selectHunk(hi: number) {
    return diff!.hunks[hi].lines.flatMap((l, li) => (isChange(l) ? [{ hunk: hi, line: li }] : []))
  }
  function selection() {
    return [...selected].map((k) => {
      const [hunk, line] = k.split(':').map(Number)
      return { hunk, line }
    })
  }
  function setFold(v: boolean) {
    fold = v
    foldStore.set(v)
    opened = new Set()
  }

  function setSbs(v: boolean) {
    sideBySide = v
    sbsStore.set(v)
  }

  /** A drawn line: `at` = [hunk, line] for hunk lines (selectable), null for unchanged gap lines. */
  type Cell = { line: DiffLine; d: LineDeco | undefined; at: [number, number] | null }
  /** the first n lines of gap g as unchanged diff lines */
  const gapCells = (g: Gap, n: number): Cell[] =>
    g.lines
      .slice(0, n)
      .map((text, i) => ({ line: { kind: ' ', text, oldNo: g.oldStart + i, newNo: g.newStart + i }, d: undefined, at: null }))
  /** side-by-side rows of the drawn part of hunk hi */
  function pairRows(hi: number) {
    const lines = diff!.hunks[hi].lines
    const cell = (li: number | null): Cell | null => (li === null ? null : { line: lines[li], d: decorated[hi].decos[li], at: [hi, li] })
    return decorated[hi].rows.map(([l, r]) => [cell(l), cell(r)] as const)
  }
  /** unified rows of the drawn part of hunk hi; like pairRows made again only with `decorated`, not when a fold opens */
  function uniRows(hi: number): Cell[] {
    const lines = diff!.hunks[hi].lines.slice(
      0,
      untrack(() => drawn.caps[hi]),
    )
    return lines.map((line, li) => ({ line, d: decorated[hi].decos[li], at: [hi, li] }))
  }

  /** Draws a line's text in its cell. By hand: a Svelte block for each coloured piece took most of a large diff's time. */
  const code = (text: string, d: LineDeco | undefined, runs: Run[] | undefined) => (td: HTMLElement) => {
    if (!d?.segs && !runs) return void (td.textContent = text)
    const span = (p: Piece) => Object.assign(document.createElement('span'), { className: p.cls, textContent: p.t })
    td.replaceChildren(...paint(text, d?.segs, runs).map((p) => (p.cls ? span(p) : p.t)))
  }

  /** the pixel size of each image shown, once it loaded ('error': the WebView cannot decode it) */
  let natural = $state.raw(new Map<ImageSide, { w: number; h: number } | 'error'>())
  function imageLoaded(img: ImageSide, el: HTMLImageElement | null) {
    // only the images of the current diff are kept
    const shown = [diff?.image?.old, diff?.image?.new]
    natural = new Map([...natural].filter(([k]) => shown.includes(k))).set(img, el ? { w: el.naturalWidth, h: el.naturalHeight } : 'error')
  }
</script>

<!-- a line's annotation (only while annotating): its commit's date and author -->
{#snippet annCell(side: Side, no: number | null | undefined)}
  {#if annotating}
    {@const s = ann[side]}
    {@const l = s && no ? s.lines[no - 1] : undefined}
    {#if s && l}
      {@const c = s.commits[l.commit]}
      <td class="ann-c" class:cont={!l.first} style:background={c.shade} title={c.tip} ondblclick={() => c.hash && showInLog(c.hash)}>
        {c.label}
      </td>
    {:else}
      <td class="ann-c"></td>
    {/if}
  {/if}
{/snippet}

{#snippet uniRow({ line: l, d, at }: Cell)}
  {@const sel = !!at && selected.has(key(...at))}
  {@const ch = !!at && selectable && isChange(l)}
  <tr class={l.kind === '\\' ? 'noeol' : lineClass(d)} class:selrow={sel}>
    <!-- the checkbox mark goes in the first of the two number cells only -->
    <td class="gut" class:sel class:clickable={ch} class:mark={ch} {...gutHandlers(at, ch)}>{l.oldNo ?? ''}</td>
    <td class="gut" class:sel class:clickable={ch} {...gutHandlers(at, ch)}>{l.newNo ?? ''}</td>
    {@render annCell(l.kind === '-' ? 'old' : 'new', l.kind === '-' ? l.oldNo : l.newNo)}
    <td class="sign">{l.kind === '\\' ? '' : l.kind}</td>
    <td class="code" {@attach code(l.text, d, l.kind === '-' ? colors?.old[l.oldNo ?? 0] : colors?.new[l.newNo ?? 0])}></td>
  </tr>
{/snippet}

{#snippet sbsCells(c: Cell | null, side: 0 | 1)}
  {#if c}
    {@const no = side === 0 ? c.line.oldNo : c.line.newNo}
    {@const sel = !!c.at && selected.has(key(...c.at))}
    {@const ch = !!c.at && selectable && isChange(c.line)}
    <td class="gut" class:r={side === 1} class:sel class:clickable={ch} class:mark={ch} {...gutHandlers(c.at, ch)}>{no ?? ''}</td>
    {@render annCell(side === 0 ? 'old' : 'new', no)}
    <td class="code {lineClass(c.d)}" class:selrow={sel} {@attach code(c.line.text, c.d, colors?.[side === 0 ? 'old' : 'new'][no ?? 0])}
    ></td>
  {:else}
    <td class="gut empty-cell" class:r={side === 1}></td>{#if annotating}<td class="ann-c empty-cell"></td>{/if}<td class="code empty-cell"
    ></td>
  {/if}
{/snippet}

{#snippet table(rows: (readonly [Cell | null, Cell | null])[] | Cell[])}
  <table class={sideBySide ? 'sbs' : 'uni'} class:annotated={annotating}>
    <tbody>
      {#each rows as row}
        {#if Array.isArray(row)}
          <tr>{@render sbsCells(row[0], 0)}{@render sbsCells(row[1], 1)}</tr>
        {:else}
          {@render uniRow(row as Cell)}
        {/if}
      {/each}
    </tbody>
  </table>
{/snippet}

<!-- gap k: its fold, or its first n lines (beside themselves in side by side) -->
{#snippet gapLines(k: number, n: number | 'fold')}
  {@const g = diff!.gaps![k]}
  {#if n === 'fold'}
    <button class="fold" onclick={() => (opened = new Set(opened).add(k))} title={t('diff.showTheseLines')}>
      ⋯ {t('diff.unchangedLines', { count: g.lines.length })}
    </button>
  {:else}
    {@const cells = gapCells(g, n)}
    {@render table(sideBySide ? cells.map((c) => [c, c] as const) : cells)}
  {/if}
{/snippet}

<!-- one version of a changed image, marked − / + as the text diff marks the old and new lines -->
{#snippet imageSide(side: Side, img: ImageSide, mime: string)}
  {@const label = side === 'old' ? t('diff.imageOld') : t('diff.imageNew')}
  {@const nat = natural.get(img)}
  <div class="img-side">
    <div class="img-head">
      <span class={side === 'old' ? 'del' : 'add'}>{side === 'old' ? '−' : '+'}</span>
      <span>{label}</span>
      <span class="dim">
        {nat && nat !== 'error' ? t('diff.imageInfo', { width: nat.w, height: nat.h, size: fmtSize(img.size) }) : fmtSize(img.size)}
      </span>
    </div>
    {#if img.data === null}
      <div class="empty">{t('diff.imageTooLarge', { size: fmtSize(img.size) })}</div>
    {:else if nat === 'error'}
      <div class="empty">{t('diff.imageUnreadable')}</div>
    {:else}
      <div class="img-box">
        <!-- a new element for each new version, so that its load event always comes -->
        {#key img}
          <img
            src="data:{mime};base64,{img.data}"
            alt={label}
            onload={(e) => imageLoaded(img, e.currentTarget as HTMLImageElement)}
            onerror={() => imageLoaded(img, null)}
          />
        {/key}
      </div>
    {/if}
  </div>
{/snippet}

<div class="diffview">
  <div class="bar">
    <span class="title ellipsis grow mono">{title}</span>
    {#if diff && !diff.binary && !diff.tooLarge}
      <span class="add">+{stats.a}</span><span class="del">−{stats.d}</span>
    {/if}
    {#if annNote}
      <span class="dim ellipsis ann-note" title={annNote}>{annNote}</span>
    {/if}
    {#if blameSides && diff?.hunks.length && !diff.untracked}
      <button
        class="flat ann"
        onclick={() => (annotating = !annotating)}
        title={annotating ? t('diff.hideAnnotationsTip') : t('diff.annotateBothTip')}
      >
        {annotating ? t('diff.closeAnnotations') : t('diff.annotate')}
      </button>
    {/if}
    {#if editFile}
      <button
        class="flat"
        disabled={!editable}
        onclick={openEditFile}
        title={editable ? t('diff.openInEditorTip') : t('diff.notInWorkingTree')}
      >
        {t('diff.openInEditor')}
      </button>
    {/if}
    {#if canIgnoreSpace && diff && !diff.untracked && !diff.binary && !diff.image && !diff.tooLarge && !diff.note}
      <button
        class="flat fold-toggle"
        class:on={app.config.settings.ignoreWhitespace}
        aria-pressed={app.config.settings.ignoreWhitespace}
        onclick={toggleIgnoring}
        title={stageable ? t('diff.ignoreWhitespaceStagingTip') : t('diff.ignoreWhitespaceTip')}
      >
        {t('diff.ignoreWhitespace')}
      </button>
    {/if}
    {#if diff?.gaps && diff.hunks.length}
      <button
        class="flat fold-toggle"
        onclick={() => setFold(!fold)}
        title={fold ? t('diff.showWholeFileTip') : t('diff.foldUnchangedTip')}
      >
        {fold ? t('diff.showWholeFile') : t('diff.collapseUnchanged')}
      </button>
    {/if}
    {#if !diff?.image}
      <div class="seg">
        <button class:on={!sideBySide} onclick={() => setSbs(false)} title={t('diff.unified')}>{t('diff.unified')}</button>
        <button class:on={sideBySide} onclick={() => setSbs(true)} title={t('diff.sideBySide')}>{t('diff.sideBySide')}</button>
      </div>
    {/if}
  </div>

  <!-- `pick`: changed lines' numbers show a checkbox mark on hover, so they look clickable -->
  <div class="body mono" class:pick={selectable}>
    {#if !diff}
      <div class="empty">{t('diff.selectFile')}</div>
    {:else if diff.note}
      <div class="empty">{diff.note}</div>
    {:else if diff.image}
      <div class="images">
        {#if diff.image.old}{@render imageSide('old', diff.image.old, diff.image.mime)}{/if}
        {#if diff.image.new}{@render imageSide('new', diff.image.new, diff.image.mime)}{/if}
      </div>
    {:else if diff.binary}
      <div class="empty">{t('diff.binaryFile')}</div>
    {:else if diff.tooLarge}
      <div class="empty">{t('diff.tooLarge')}</div>
    {:else if !diff.hunks.length}
      <div class="empty">
        {noHunksText(diff.header)}
      </div>
    {:else}
      <!-- at the top, where it is seen before scrolling. Once lines are selected, their buttons take the
           tip's place and stay in view. Both always have their space: if the lines moved under the mouse
           on the press that selects the first one, a drag would start on another line -->
      {#if selectable}
        <div class="select-row" class:on={selected.size > 0}>
          <div class="dim tip-text">{t('diff.selectTip')}</div>
          <!-- in a scrolled diff the buttons appear over its first lines, so under a mouse that pressed
               there: the second click of a double-click is not for them -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="acts" onclickcapture={(e) => e.timeStamp - pressedAt < 500 && e.stopPropagation()}>
            <span class="muted">{t('diff.linesSelected', { count: selected.size })}</span>
            {#if mode === 'unstaged'}
              <button class="primary small" onclick={() => onApply?.('stage', selection())}>{t('diff.stageSelected')}</button>
              <button class="small" onclick={() => onApply?.('discard', selection())}>{t('diff.rollbackSelected')}</button>
            {:else}
              <button class="primary small" onclick={() => onApply?.('unstage', selection())}>{t('diff.unstageSelected')}</button>
            {/if}
            <button class="flat small" onclick={() => (selected = new Set())}>{t('diff.clear')}</button>
          </div>
        </div>
      {:else if stageable}
        <div class="select-row"><div class="dim">{t('diff.ignoringTip')}</div></div>
      {/if}
      {#each diff.hunks as _, hi}
        {@const gap = drawn.gaps[hi]}
        {#if gap !== null}{@render gapLines(hi, gap)}{/if}
        {#if drawn.caps[hi]}
          <!-- the @@ range line means nothing to a reader: the bar holds the hunk buttons, or without
             them only separates hunks when no gap lines (or their fold) stand between -->
          {#if selectable || (!diff.gaps && hi > 0)}
            <div class="hunk-head" class:thin={!selectable}>
              <span class="grow"></span>
              {#if selectable}
                {#if mode === 'unstaged'}
                  <button class="flat small" onclick={() => onApply?.('stage', selectHunk(hi))}>{t('diff.stageHunk')}</button>
                  <button class="flat small" onclick={() => onApply?.('discard', selectHunk(hi))}>{t('diff.rollbackHunk')}</button>
                {:else}
                  <button class="flat small" onclick={() => onApply?.('unstage', selectHunk(hi))}>{t('diff.unstageHunk')}</button>
                {/if}
              {/if}
            </div>
          {/if}
          {@render table(sideBySide ? pairRows(hi) : uniRows(hi))}
        {/if}
      {/each}
      {@const tail = drawn.gaps[diff.hunks.length]}
      {#if tail !== null}{@render gapLines(diff.hunks.length, tail)}{/if}
      {#if drawn.hidden > 0}
        <div class="info">
          {t('diff.moreLinesHidden', counted(drawn.hidden))}
          <button class="flat small" onclick={() => (showAll = true)}>{t('diff.showAll')}</button>
        </div>
      {/if}
    {/if}
  </div>
</div>

<svelte:window onmouseup={() => (drag = null)} />

<style>
  .diffview {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    background: var(--bg2);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 4px 8px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
    min-height: 34px;
  }
  .title {
    flex-basis: 160px;
    font-size: 12px;
  }
  .add {
    color: var(--ok);
    font-family: var(--mono);
    font-size: 12px;
  }
  .del {
    color: var(--danger-text);
    font-family: var(--mono);
    font-size: 12px;
  }
  .seg {
    display: flex;
  }
  .ann {
    font-size: 12px;
    padding: 2px 8px;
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
  .body {
    flex: 1;
    overflow: auto;
    user-select: text;
    -webkit-user-select: text;
  }
  .info {
    padding: 6px 10px;
    color: var(--fg2);
    font-family: var(--ui);
  }
  .hunk-head {
    display: flex;
    align-items: center;
    gap: 4px;
    position: sticky;
    left: 0;
    background: var(--panel);
    color: var(--fg2);
    padding: 2px 8px;
    font-size: 11.5px;
    border-top: 1px solid var(--border);
    user-select: none;
  }
  .fold {
    display: block;
    width: 100%;
    text-align: left;
    border: none;
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    border-radius: 0;
    background: var(--panel);
    color: var(--fg3);
    font-family: var(--ui);
    font-size: 11.5px;
    padding: 1px 8px;
    cursor: pointer;
  }
  .fold:hover {
    color: var(--fg);
    background: var(--hover);
  }
  .fold-toggle {
    font-size: 12px;
    padding: 2px 8px;
  }
  .fold-toggle.on {
    background: var(--sel);
  }
  .hunk-head.thin {
    height: 6px;
    padding: 0;
  }
  .small {
    font-family: var(--ui);
    font-size: 11.5px;
    padding: 0 6px;
  }
  table {
    border-collapse: collapse;
    width: 100%;
    font-size: 12px;
    line-height: 18px;
  }
  table.sbs {
    table-layout: fixed;
  }
  .sbs {
    --gut: 52px;
  }
  .sbs .gut {
    width: var(--gut);
  }
  .sbs td.code {
    width: calc(50% - var(--gut));
    overflow: hidden;
    text-overflow: clip;
  }
  .sbs td.r {
    border-left: 1px solid var(--border2);
  }
  /* annotations: a fixed-width column beside the line numbers */
  .ann-c {
    width: 150px;
    max-width: 150px;
    padding: 0 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--fg2);
    font-family: var(--ui);
    font-size: 11px;
    user-select: none;
    border-right: 1px solid var(--border);
  }
  .ann-c.cont {
    color: var(--fg3);
  }
  .sbs.annotated td.code {
    width: calc(50% - var(--gut) - 150px);
  }
  .ann-note {
    max-width: 260px;
    font-size: 12px;
  }
  td {
    padding: 0;
    vertical-align: top;
  }
  .gut {
    width: 46px;
    min-width: 46px;
    text-align: right;
    padding: 0 6px;
    color: var(--fg3);
    user-select: none;
    background: var(--panel);
    position: relative;
  }
  .gut.clickable {
    cursor: pointer;
  }
  .gut.clickable:hover {
    color: var(--fg);
    background: var(--hover);
  }
  .gut.sel,
  .gut.sel.clickable:hover {
    background: var(--accent);
    color: #fff;
  }
  /* a checkbox at the left of a changed line's number: empty while the mouse is over the diff,
     checked (always) when the line is selected. Its cell keeps the 16px it stands in free of
     digits, and the columns that hold it are wide enough for 5 digits beside it. */
  .gut.mark {
    padding-left: 16px;
  }
  .pick .uni .gut:first-child {
    min-width: 58px;
  }
  .pick .sbs {
    --gut: 64px;
  }
  .pick:hover .gut.mark::before,
  .gut.mark.sel::before {
    content: '';
    position: absolute;
    left: 3px;
    top: 5px;
    width: 8px;
    height: 8px;
    border: 1px solid currentColor;
    border-radius: 2px;
    opacity: 0.7;
  }
  .gut.mark.sel::before {
    opacity: 1;
  }
  .gut.mark.sel::after {
    content: '';
    position: absolute;
    left: 6px;
    top: 6px;
    width: 2px;
    height: 5px;
    box-sizing: content-box;
    border: solid currentColor;
    border-width: 0 1.5px 1.5px 0;
    transform: rotate(45deg);
  }
  .sign {
    width: 16px;
    text-align: center;
    color: var(--fg3);
    user-select: none;
  }
  .code {
    white-space: pre;
    padding-right: 12px;
    tab-size: 4;
  }
  .sbs .code {
    white-space: pre-wrap;
    word-break: break-all;
  }
  tr.add-l,
  td.add-l {
    background: var(--add-bg);
  }
  tr.del-l,
  td.del-l {
    background: var(--del-bg);
  }
  tr.mod-l,
  td.mod-l {
    background: var(--mod-bg);
  }
  tr.mod-l.selrow,
  td.mod-l.selrow {
    background: var(--mod-sel);
  }
  /* words replaced, inserted and deleted inside a modified line */
  .code > :global(.w-mod),
  .code > :global(.w-add),
  .code > :global(.w-del) {
    border-radius: 2px;
  }
  .code > :global(.w-mod) {
    background: var(--mod-strong);
  }
  .code > :global(.w-add) {
    background: var(--w-add);
  }
  .code > :global(.w-del) {
    background: var(--w-del);
  }
  /* syntax colours: readable (4.5:1) on every line background, but not on a selected line's */
  .code > :global(.s-kw) {
    color: var(--s-kw);
  }
  .code > :global(.s-str) {
    color: var(--s-str);
  }
  .code > :global(.s-num) {
    color: var(--s-num);
  }
  .code > :global(.s-com) {
    color: var(--s-com);
  }
  .code > :global(.s-fn) {
    color: var(--s-fn);
  }
  .code > :global(.s-ty) {
    color: var(--s-ty);
  }
  .code > :global(.s-at) {
    color: var(--s-at);
  }
  .code > :global(.s-me) {
    color: var(--s-me);
  }
  .selrow :global([class^='s-']) {
    color: inherit;
  }
  tr.add-l.selrow,
  td.add-l.selrow {
    background: var(--add-strong);
  }
  tr.del-l.selrow,
  td.del-l.selrow {
    background: var(--del-strong);
  }
  tr.noeol {
    color: var(--fg3);
    font-style: italic;
  }
  .empty-cell {
    background: repeating-linear-gradient(135deg, transparent 0 4px, var(--border) 4px 5px);
  }
  .select-row {
    display: grid;
    position: sticky;
    left: 0;
    align-items: center;
    font-family: var(--ui);
    font-size: 11.5px;
    padding: 4px 10px;
    user-select: none;
  }
  .select-row > * {
    grid-area: 1 / 1;
  }
  .select-row .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
  }
  .select-row:not(.on) .acts,
  .select-row.on .tip-text {
    visibility: hidden;
  }
  .select-row.on {
    top: 0;
    z-index: 2;
    background: var(--panel);
  }
  /* changed images: the versions side by side, each scaled down to fit its half, never up */
  .images {
    display: flex;
    height: 100%;
    min-height: 160px;
  }
  .img-side {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .img-side + .img-side {
    border-left: 1px solid var(--border2);
  }
  .img-head {
    display: flex;
    gap: 6px;
    padding: 4px 10px;
    font-family: var(--ui);
    font-size: 12px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
  .img-box {
    flex: 1;
    position: relative;
    margin: 12px;
  }
  .img-box img {
    position: absolute;
    inset: 0;
    margin: auto;
    max-width: 100%;
    max-height: 100%;
    /* a checkerboard behind the image, where it is transparent */
    background: repeating-conic-gradient(#d6d6d6 0 25%, #fff 0 50%) 0 0 / 16px 16px;
  }
</style>
