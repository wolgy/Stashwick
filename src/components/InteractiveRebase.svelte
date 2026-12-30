<script lang="ts">
  import Icon from './Icon.svelte'
  import Panel from './Panel.svelte'
  import { tick, untrack } from 'svelte'
  import type { RebaseAction, RebaseCommit } from '../lib/api'
  import {
    planGroups,
    groupByRow,
    groupMessage,
    hasSquash,
    planErrors,
    planUnchanged,
    planSteps,
    type Group,
    type PlanError,
    type PlanRow,
  } from '../lib/rebasePlan'
  import { dragOver, dragStarted } from '../lib/reorder'
  import { app } from '../lib/store.svelte'
  import { runInteractiveRebase } from '../lib/actions'
  import { fmtDate, short, mod, modLabel } from '../lib/ui'
  import { t, type Key } from '../lib/i18n'
  import Rich from '../lib/i18n/Rich.svelte'

  interface Row extends PlanRow {
    c: RebaseCommit
  }

  // hint: a message key, translated where it is shown
  const ACTIONS: { value: RebaseAction; key: string; hint: Key }[] = [
    { value: 'pick', key: 'p', hint: 'rebase.hintPick' },
    { value: 'reword', key: 'r', hint: 'rebase.hintReword' },
    { value: 'edit', key: 'e', hint: 'rebase.hintEdit' },
    { value: 'squash', key: 's', hint: 'rebase.hintSquash' },
    { value: 'fixup', key: 'f', hint: 'rebase.hintFixup' },
    { value: 'drop', key: 'd', hint: 'rebase.hintDrop' },
  ]

  let rows = $state<Row[]>([])
  /** combined messages edited by hand, by the hash of the group's first commit */
  let combined = $state<Record<string, string>>({})
  let sel = $state(0)
  let running = $state(false)
  let listEl = $state<HTMLDivElement>()

  const task = $derived(app.rebase)
  const pushed = $derived(new Set(task?.pushed ?? []))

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

  // what gets written into history: see rebasePlan.ts
  const groups = $derived(planGroups(rows))
  const groupOf = $derived(groupByRow(groups))
  const messageOf = (g: Group) => groupMessage(rows, g, combined)
  const squashGroups = $derived(groups.filter((g) => !g.bad && hasSquash(rows, g)))
  const errors = $derived(planErrors(rows, groups, combined).map(errorText))
  const unchanged = $derived(planUnchanged(rows, task?.commits ?? []))
  function errorText(e: PlanError) {
    if (e.kind === 'cantCombine') return t('rebase.cantCombine', { hash: short(e.hash), action: e.action })
    if (e.kind === 'allDropped') return t('rebase.allDropped')
    return t('rebase.emptyMessage', { hash: short(e.hash) })
  }
  const pushedCount = $derived(rows.filter((r) => pushed.has(r.c.hash)).length)
  const edits = $derived(rows.filter((r) => r.action === 'edit').length)

  async function start() {
    if (!task || running || errors.length || unchanged) return
    running = true
    try {
      if (await runInteractiveRebase(task.from, planSteps(rows, groups, combined))) app.rebase = null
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
    if (!drag.active && !dragStarted(drag.startY, e.clientY)) return
    drag.active = true
    drag.to = dragOver(listEl, '.rrow', e.clientY)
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

{#if task}
  {@const title = t('rebase.title', { from: short(task.from) })}
  <!-- the backdrop doesn't close it: a stray click would lose the edited list -->
  <Panel {title} size="large" onclose={close} closeDisabled={running} backdropCloses={false}>
    {#snippet heading()}{title} <span class="dim">({t('common.commits', { count: task!.commits.length })})</span>{/snippet}
    <div class="hintline dim small">
      {t('rebase.help')}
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
            <span class="grip dim" title={t('rebase.dragToReorder')}>⋮⋮</span>
            <select
              bind:value={r.action}
              disabled={running}
              title={t(ACTIONS.find((a) => a.value === r.action)?.hint ?? 'rebase.hintPick')}
              onfocus={() => (sel = i)}
            >
              {#each ACTIONS as a}<option value={a.value} title={t(a.hint)}>{a.value}</option>{/each}
            </select>
            <span class="mono dim">{short(r.c.hash)}</span>
            <span class="subj grow ellipsis" title={r.c.message}>
              {#if r.action === 'squash' || r.action === 'fixup'}<span class="dim">↳ </span>{/if}{r.action === 'reword'
                ? r.msg.split('\n')[0]
                : r.c.subject}
            </span>
            {#if into}
              <span
                class="into small ellipsis"
                title={t(r.action === 'squash' ? 'rebase.squashedInto' : 'rebase.fixedUpInto', {
                  hash: short(into.c.hash),
                  subject: into.c.subject,
                })}
              >
                {t('rebase.intoHash', { hash: short(into.c.hash) })}
              </span>
            {:else if g?.bad}
              <span class="into small bad">{t('rebase.nothingToCombineInto')}</span>
            {/if}
            {#if pushed.has(r.c.hash)}<span class="tag warn" title={t('rebase.alreadyPushedTo', { upstream: task.upstream ?? '' })}>
                {t('rebase.pushed')}
              </span>{/if}
            <span class="dim small ellipsis author">{r.c.author}</span>
            <span class="dim small date">{fmtDate(r.c.time)}</span>
          </div>
          {#if r.action === 'reword'}
            {#if g && hasSquash(rows, g)}
              <div class="note dim small">{t('rebase.rewordInCombined')}</div>
            {:else}
              <textarea rows="3" bind:value={r.msg} disabled={running} placeholder={t('rebase.newCommitMessage')} spellcheck="false"
              ></textarea>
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
                <Rich
                  k="rebase.combinedFor"
                  p={{ hash: short(h), count: g.members.length, hashes: g.members.map((m) => short(rows[m].c.hash)).join(', ') }}
                />
              </span>
              {#if combined[h] !== undefined}
                <button
                  class="flat small"
                  disabled={running}
                  onclick={(e) => {
                    e.preventDefault()
                    delete combined[h]
                  }}
                  title={t('rebase.rebuildMessage')}
                >
                  {t('rebase.reset')}
                </button>
              {/if}
            </span>
            <textarea
              rows="5"
              value={messageOf(g) ?? ''}
              disabled={running}
              oninput={(e) => (combined[h] = e.currentTarget.value)}
              spellcheck="false"></textarea>
          </label>
        {/each}
      </div>
    {/if}

    <div class="foot">
      {#each errors as e}<div class="err small">{e}</div>{/each}
      {#if pushedCount}
        <div class="warn small">
          <Icon name="warning" inline />
          {pushedCount === rows.length
            ? t('rebase.allPushed', { upstream: task.upstream ?? '' })
            : t('rebase.somePushed', { count: pushedCount, upstream: task.upstream ?? '' })}
        </div>
      {/if}
      {#if edits}<div class="dim small">{t('rebase.editStops')}</div>{/if}
      <div class="row buttons">
        <span class="dim small grow">
          {t('rebase.result', { count: groups.length, now: rows.length })}
        </span>
        <button disabled={running} onclick={startOver} title={t('rebase.undoAll')}>{t('rebase.startOver')}</button>
        <button disabled={running} onclick={close}>{t('common.cancel')}</button>
        <button class="primary" disabled={running || !!errors.length || unchanged} onclick={start} title="{modLabel}Enter">
          {running ? t('rebase.rebasing') : t('rebase.startRebasing')}
        </button>
      </div>
    </div>
  </Panel>
{/if}

<style>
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
    color: var(--accent-text);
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
  .bad {
    color: var(--danger-text);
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
  .lbl :global(code) {
    font-family: var(--mono);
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
