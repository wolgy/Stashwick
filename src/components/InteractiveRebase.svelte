<script lang="ts">
  import { tick, untrack } from 'svelte'
  import type { RebaseAction, RebaseCommit, RebaseStep } from '../lib/api'
  import { app, fmtDate, short, mod, modLabel } from '../lib/store.svelte'
  import { runInteractiveRebase } from '../lib/actions'

  interface Row {
    c: RebaseCommit
    action: RebaseAction
    /** the new message when reworded */
    msg: string
  }
  /** a kept commit and the squash / fixup rows combined into it */
  interface Group {
    lead: number
    members: number[]
    /** a squash / fixup with no kept commit above it */
    bad: boolean
  }

  const ACTIONS: { value: RebaseAction; key: string; hint: string }[] = [
    { value: 'pick', key: 'p', hint: 'Keep the commit' },
    { value: 'reword', key: 'r', hint: 'Keep the commit, change its message' },
    { value: 'edit', key: 'e', hint: 'Stop after this commit to amend it, then Continue' },
    { value: 'squash', key: 's', hint: 'Combine into the commit above and edit the combined message' },
    { value: 'fixup', key: 'f', hint: "Combine into the commit above, discard this commit's message" },
    { value: 'drop', key: 'd', hint: 'Remove the commit' },
  ]

  let rows = $state<Row[]>([])
  /** combined messages edited by hand, by the hash of the group's first commit */
  let combined = $state<Record<string, string>>({})
  let sel = $state(0)
  let running = $state(false)
  let listEl = $state<HTMLDivElement>()

  const t = $derived(app.rebase)
  const pushed = $derived(new Set(t?.pushed ?? []))

  function startOver() {
    rows = (app.rebase?.commits ?? []).map((c) => ({ c, action: 'pick' as RebaseAction, msg: c.message }))
    combined = {}
    sel = 0
  }
  $effect(() => {
    if (!app.rebase) return
    untrack(startOver)
    tick().then(() => listEl?.focus())
  })

  const groups = $derived.by(() => {
    const out: Group[] = []
    rows.forEach((r, i) => {
      if (r.action === 'drop') return
      const combine = r.action === 'squash' || r.action === 'fixup'
      if (combine && out.length) out[out.length - 1].members.push(i)
      else out.push({ lead: i, members: [], bad: combine })
    })
    return out
  })
  const groupOf = $derived.by(() => {
    const m = new Map<number, Group>()
    for (const g of groups) for (const i of [g.lead, ...g.members]) m.set(i, g)
    return m
  })
  const hasSquash = (g: Group) => g.members.some((i) => rows[i].action === 'squash')
  const leadMessage = (g: Group) => (rows[g.lead].action === 'reword' ? rows[g.lead].msg : rows[g.lead].c.message)
  /** like the Squash dialog: the messages of the commit and of each squashed one (fixups are left out) */
  const defaultCombined = (g: Group) =>
    [leadMessage(g), ...g.members.filter((i) => rows[i].action === 'squash').map((i) => rows[i].c.message)].join('\n\n')
  /** the group's final message, or null when its first commit keeps its own */
  function messageOf(g: Group): string | null {
    if (hasSquash(g)) return combined[rows[g.lead].c.hash] ?? defaultCombined(g)
    return rows[g.lead].action === 'reword' ? rows[g.lead].msg : null
  }
  const squashGroups = $derived(groups.filter((g) => !g.bad && hasSquash(g)))

  const errors = $derived.by(() => {
    const e: string[] = []
    for (const g of groups.filter((g) => g.bad))
      e.push(`${short(rows[g.lead].c.hash)} can't be ${rows[g.lead].action}: there is no kept commit above it to combine it into.`)
    if (!groups.length) e.push('All commits are dropped. Keep at least one.')
    for (const g of groups) {
      const m = g.bad ? null : messageOf(g)
      if (m !== null && !m.trim()) e.push(`The message for ${short(rows[g.lead].c.hash)} is empty.`)
    }
    return e
  })
  const unchanged = $derived(
    rows.every(
      (r, i) => r.c.hash === t?.commits[i]?.hash && (r.action === 'pick' || (r.action === 'reword' && r.msg.trim() === r.c.message.trim())),
    ),
  )
  const pushedCount = $derived(rows.filter((r) => pushed.has(r.c.hash)).length)
  const edits = $derived(rows.filter((r) => r.action === 'edit').length)

  const steps = (): RebaseStep[] =>
    rows.map((r, i) => {
      const g = groupOf.get(i)
      return { hash: r.c.hash, action: r.action, message: g && g.lead === i && !g.bad ? messageOf(g) : null }
    })

  async function start() {
    if (!t || running || errors.length || unchanged) return
    running = true
    try {
      if (await runInteractiveRebase(t.from, steps())) app.rebase = null
    } finally {
      running = false
    }
  }
  function close() {
    if (!running) app.rebase = null
  }

  function move(from: number, to: number) {
    if (from === to || from < 0 || to < 0 || to >= rows.length) return
    const list = [...rows]
    const [r] = list.splice(from, 1)
    list.splice(to, 0, r)
    rows = list
    sel = to
  }

  // ───── drag to reorder (pointer events, like the sidebar) ─────
  let drag = $state<{ from: number; startY: number; active: boolean; to: number } | null>(null)
  function dragStart(e: PointerEvent, i: number) {
    if (e.button !== 0 || running) return
    const tgt = e.target as HTMLElement
    if (tgt.closest('select, textarea, input, button')) return
    sel = i
    drag = { from: i, startY: e.clientY, active: false, to: i }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }
  function dragMove(e: PointerEvent) {
    if (!drag || !listEl) return
    if (!drag.active && Math.abs(e.clientY - drag.startY) < 5) return
    drag.active = true
    const items = [...listEl.querySelectorAll<HTMLElement>('.rrow')]
    let to = items.length
    for (let i = 0; i < items.length; i++) {
      const r = items[i].getBoundingClientRect()
      if (e.clientY < r.top + r.height / 2) {
        to = i
        break
      }
    }
    drag.to = to
    const lr = listEl.getBoundingClientRect()
    if (e.clientY < lr.top + 20) listEl.scrollTop -= 8
    else if (e.clientY > lr.bottom - 20) listEl.scrollTop += 8
  }
  function dragEnd() {
    if (!drag) return
    const { from, active, to } = drag
    drag = null
    if (active) move(from, to > from ? to - 1 : to)
  }

  function onListKey(e: KeyboardEvent) {
    if (running) return
    const tgt = e.target as HTMLElement
    if (tgt instanceof HTMLTextAreaElement || tgt instanceof HTMLInputElement) return
    const rowEl = tgt.closest<HTMLElement>('[data-i]')
    const i = rowEl ? Number(rowEl.dataset.i) : sel
    const up = e.key === 'ArrowUp'
    if (e.altKey && (up || e.key === 'ArrowDown')) {
      e.preventDefault()
      move(i, i + (up ? -1 : 1))
      return
    }
    if (tgt instanceof HTMLSelectElement) return
    if (up || e.key === 'ArrowDown') {
      e.preventDefault()
      sel = Math.max(0, Math.min(rows.length - 1, sel + (up ? -1 : 1)))
      listEl?.querySelector<HTMLElement>(`[data-i="${sel}"]`)?.scrollIntoView({ block: 'nearest' })
      return
    }
    const a = !e.altKey && !e.ctrlKey && !e.metaKey && ACTIONS.find((x) => x.key === e.key.toLowerCase())
    if (a && rows[sel]) {
      e.preventDefault()
      rows[sel].action = a.value
    }
  }
  function onWindowKey(e: KeyboardEvent) {
    if (!app.rebase || app.dialog) return
    if (e.key === 'Escape') {
      e.preventDefault()
      close()
    } else if (e.key === 'Enter' && mod(e)) {
      e.preventDefault()
      start()
    }
  }
</script>

<svelte:window onkeydown={onWindowKey} />

{#if t}
  <div class="back">
    <div class="panel" role="dialog" aria-modal="true">
      <div class="head row">
        <b class="grow ellipsis">Interactively Rebase from {short(t.from)} <span class="dim">({t.commits.length} commit{t.commits.length === 1 ? '' : 's'})</span></b>
        <button class="flat" disabled={running} onclick={close}>✕</button>
      </div>
      <div class="hint dim small">
        Oldest first: commits are applied from top to bottom. Squash and fixup combine a commit into the kept commit above it.
        Drag or Alt+↑/↓ to reorder; P R E S F D set the action.
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="list" class:dragging={drag?.active} bind:this={listEl} tabindex="0" role="listbox" onkeydown={onListKey}>
        {#each rows as r, i (r.c.hash)}
          {@const g = groupOf.get(i)}
          {@const into = g && g.lead !== i ? rows[g.lead] : null}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            class="rrow {r.action}"
            class:sel={sel === i}
            class:drop-before={drag?.active && drag.to === i}
            class:drop-after={drag?.active && drag.to === rows.length && i === rows.length - 1}
            class:dragged={drag?.active && drag.from === i}
            data-i={i}
            role="option"
            aria-selected={sel === i}
            tabindex="-1"
            onclick={() => (sel = i)}
            onpointerdown={(e) => dragStart(e, i)}
            onpointermove={dragMove}
            onpointerup={dragEnd}
            onpointercancel={() => (drag = null)}
          >
            <div class="line row">
              <span class="grip dim" title="Drag to reorder">⋮⋮</span>
              <select bind:value={r.action} disabled={running} title={ACTIONS.find((a) => a.value === r.action)?.hint} onfocus={() => (sel = i)}>
                {#each ACTIONS as a}<option value={a.value} title={a.hint}>{a.value}</option>{/each}
              </select>
              <span class="mono dim">{short(r.c.hash)}</span>
              <span class="subj grow ellipsis" title={r.c.message}>
                {#if r.action === 'squash' || r.action === 'fixup'}<span class="dim">↳ </span>{/if}{r.action === 'reword' ? r.msg.split('\n')[0] : r.c.subject}
              </span>
              {#if into}
                <span class="into small ellipsis" title="{r.action === 'squash' ? 'Squashed' : 'Fixed up'} into {short(into.c.hash)} {into.c.subject}">into {short(into.c.hash)}</span>
              {:else if g?.bad}
                <span class="into small bad">nothing to combine into</span>
              {/if}
              {#if pushed.has(r.c.hash)}<span class="tag warn" title="Already pushed to {t.upstream}">pushed</span>{/if}
              <span class="dim small ellipsis author">{r.c.author}</span>
              <span class="dim small date">{fmtDate(r.c.time)}</span>
            </div>
            {#if r.action === 'reword'}
              {#if g && hasSquash(g)}
                <div class="note dim small">The new message is set in the combined message below.</div>
              {:else}
                <textarea rows="3" bind:value={r.msg} disabled={running} placeholder="New commit message" spellcheck="false"></textarea>
              {/if}
            {/if}
          </div>
        {/each}
      </div>

      {#if squashGroups.length}
        <div class="msgs">
          {#each squashGroups as g (rows[g.lead].c.hash)}
            {@const h = rows[g.lead].c.hash}
            <label class="field">
              <span class="row lbl">
                <span class="grow ellipsis">
                  Combined message for <span class="mono">{short(h)}</span>
                  + {g.members.length} commit{g.members.length === 1 ? '' : 's'}
                  ({g.members.map((m) => short(rows[m].c.hash)).join(', ')})
                </span>
                {#if combined[h] !== undefined}
                  <button class="flat small" disabled={running} onclick={(e) => { e.preventDefault(); delete combined[h] }} title="Rebuild it from the commit messages">Reset</button>
                {/if}
              </span>
              <textarea rows="5" value={messageOf(g) ?? ''} disabled={running} oninput={(e) => (combined[h] = e.currentTarget.value)} spellcheck="false"></textarea>
            </label>
          {/each}
        </div>
      {/if}

      <div class="foot">
        {#each errors as e}<div class="err small">{e}</div>{/each}
        {#if pushedCount}
          <div class="warn small">
            ⚠ {pushedCount === rows.length ? 'These commits are' : `${pushedCount} of these commits are`} already pushed to {t.upstream}. After rebasing you'll need to force push.
          </div>
        {/if}
        {#if edits}<div class="dim small">The rebase stops after each commit marked edit: amend it, then click Continue in the banner.</div>{/if}
        <div class="row buttons">
          <span class="dim small grow">
            Result: {groups.length} commit{groups.length === 1 ? '' : 's'} (now {rows.length}). Uncommitted changes are stashed and restored.
          </span>
          <button disabled={running} onclick={startOver} title="Undo all changes to the list">Start Over</button>
          <button disabled={running} onclick={close}>Cancel</button>
          <button class="primary" disabled={running || !!errors.length || unchanged} onclick={start} title="{modLabel}Enter">
            {running ? 'Rebasing…' : 'Start Rebasing'}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .back {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.35);
    z-index: 60;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 6vh;
  }
  .panel {
    width: 880px;
    max-width: 94vw;
    max-height: 86vh;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border: 1px solid var(--border2);
    border-radius: 8px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.45);
  }
  .head {
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  .hint {
    padding: 6px 12px;
  }
  .small {
    font-size: 12px;
  }
  .list {
    flex: 1 1 auto;
    min-height: 80px;
    overflow-y: auto;
    border-top: 1px solid var(--border);
    border-bottom: 1px solid var(--border);
    outline: none;
  }
  .list.dragging {
    cursor: grabbing;
  }
  .rrow {
    padding: 3px 12px 3px 6px;
    border-bottom: 1px solid var(--border);
    outline: none;
  }
  .rrow.sel {
    background: var(--sel-inactive);
  }
  .list:focus-within .rrow.sel {
    background: var(--sel);
  }
  .rrow.drop-before {
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .rrow.drop-after {
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .rrow.dragged {
    opacity: 0.5;
  }
  .line {
    gap: 8px;
    min-height: 26px;
  }
  .grip {
    cursor: grab;
    letter-spacing: -3px;
    padding: 0 4px 0 2px;
  }
  select {
    width: 84px;
    padding: 1px 4px;
  }
  .rrow.drop .subj,
  .rrow.drop .mono {
    text-decoration: line-through;
    color: var(--fg3);
  }
  .rrow.squash .subj,
  .rrow.fixup .subj {
    padding-left: 10px;
  }
  .into {
    color: var(--accent);
    flex: none;
    max-width: 160px;
  }
  .author {
    width: 110px;
    flex: none;
    text-align: right;
  }
  .date {
    width: 130px;
    flex: none;
    text-align: right;
  }
  .rrow textarea {
    display: block;
    width: calc(100% - 22px);
    margin: 3px 0 4px 22px;
  }
  .note {
    margin: 2px 0 3px 22px;
  }
  .tag {
    font-size: 10.5px;
    padding: 0 5px;
    border-radius: 4px;
    border: 1px solid var(--border2);
    flex: none;
  }
  .tag.warn,
  .warn {
    color: var(--warn);
    border-color: var(--warn);
  }
  .err,
  .bad {
    color: var(--danger);
  }
  .msgs {
    padding: 8px 12px 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
    max-height: 32vh;
    flex: none;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .lbl {
    color: var(--fg2);
    font-size: 12px;
  }
  .foot {
    padding: 8px 12px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .buttons {
    gap: 8px;
    margin-top: 4px;
  }
</style>
