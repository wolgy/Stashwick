<script lang="ts">
  import Caret from './Caret.svelte'
  import { tick } from 'svelte'
  import { app, type RefScope } from '../lib/store.svelte'
  import type { BranchInfo } from '../lib/api'
  import { fuzzyMatch, filterRefs, listNav, revLabel } from '../lib/ui'
  import { t } from '../lib/i18n'

  // Pick a branch, tag or any revision for one side of a comparison or a dialog's field (same fuzzy
  // search as the Branches popup). With `worktree`, "Working tree" (null) can be picked too. `refs`
  // limits it to local branches (to check one out in a new worktree: those checked out already are
  // last and disabled), remote ones or the ones given. `field`: as wide as the dialog, its label is above it.
  let {
    value,
    prefix,
    worktree = false,
    refs: scope = 'any',
    field = false,
    onPick,
  }: {
    value: string | null
    prefix: string
    worktree?: boolean
    refs?: RefScope
    field?: boolean
    onPick: (v: string | null) => void
  } = $props()

  let open = $state(false)
  let picker = $state<HTMLDivElement>()
  /** where the popup goes: placed in the window, as a dialog's scrolling content would cut it off */
  let place = $state('')
  const POP_W = 360
  let q = $state('')
  let active = $state(0)
  let input = $state<HTMLInputElement>()
  let list = $state<HTMLDivElement>()

  type Item = { key: string; value: string | null; text: string; hint: string; disabled?: boolean }
  /** names a branch and a tag share: git takes the short one for the tag, or refuses it */
  const shared = $derived.by(() => {
    const seen = new Set<string>()
    return new Set(app.branches.filter((b) => seen.size === seen.add(b.name).size).map((b) => b.name))
  })
  const matching = $derived.by((): Item[] => {
    if (Array.isArray(scope))
      return scope.filter((o) => fuzzyMatch(q, o.label)).map((o) => ({ key: o.value, value: o.value, text: o.label, hint: '' }))
    const refs = filterRefs(app.branches, q)
    const item = (b: BranchInfo, hint = '', value = b.name): Item => ({ key: b.full, value, text: b.name, hint })
    if (scope === 'remote') return refs.remotes.map((b) => item(b, t('refs.hintRemote')))
    if (scope === 'local') {
      return [
        ...refs.locals.filter((b) => !b.worktree).map((b) => item(b)),
        ...refs.locals.filter((b) => b.worktree).map((b) => ({ ...item(b, t('refs.worktree')), disabled: true })),
      ]
    }
    const out: Item[] = []
    const add = (b: BranchInfo, hint: string) => out.push(item(b, hint, shared.has(b.name) ? b.full : b.name))
    if (worktree && (fuzzyMatch(q, 'working tree') || fuzzyMatch(q, t('common.workingTree'))))
      out.push({ key: 'wt', value: null, text: t('common.workingTree'), hint: t('refs.hintWorkingTree') })
    for (const b of refs.locals) add(b, b.current ? t('refs.hintCurrent') : t('refs.hintLocal'))
    for (const b of refs.remotes) add(b, t('refs.hintRemote'))
    for (const b of refs.tags) add(b, t('refs.hintTag'))
    // anything else git understands: a hash, HEAD~3, a stash…
    const rev = q.trim()
    if (rev && !out.some((i) => i.text === rev)) {
      const item = { key: 'rev', value: rev, text: rev, hint: t('refs.hintRevision') }
      if (rev === 'HEAD' || /^[0-9a-f]{4,40}$/i.test(rev) || /[~^@:]/.test(rev) || !out.length) out.unshift(item)
      else out.push(item)
    }
    return out
  })
  /** the name typed in full comes first, so that Enter takes it and not a longer one */
  const items = $derived.by(() => {
    const exact = (i: Item) => i.key !== 'rev' && i.text === q.trim()
    return [...matching.filter(exact), ...matching.filter((i) => !exact(i))]
  })

  async function show() {
    const r = picker!.getBoundingClientRect()
    const below = window.innerHeight - r.bottom - 8
    const above = r.top - 8
    const up = below < 240 && above > below
    const left = Math.max(4, Math.min(r.left, window.innerWidth - POP_W - 8))
    const height = Math.min(up ? above : below, window.innerHeight * 0.6)
    place = `left:${left}px;${up ? `bottom:${window.innerHeight - r.top + 4}px` : `top:${r.bottom + 4}px`};max-height:${height}px`
    open = true
    q = ''
    active = 0
    await tick()
    input?.focus()
  }
  function pick(i: Item | undefined) {
    if (!i || i.disabled) return
    open = false
    if (i.value !== value) onPick(i.value)
  }
  /** Closed by a click elsewhere: a dialog's field keeps a name or revision typed in full, as a text field would. */
  function leave() {
    if (!open) return
    if (field && items[0]?.text === q.trim()) pick(items[0])
    open = false
  }
  /** While the list is open every key is its own, wherever the focus is: a dialog would take Enter and Escape. */
  function onKey(e: KeyboardEvent) {
    if (!open) return
    input?.focus()
    const n = listNav(e, active, items.length)
    if (n !== null) {
      active = n
      tick().then(() => list?.querySelector('.active')?.scrollIntoView({ block: 'nearest' }))
    } else if (e.key === 'Escape') {
      e.stopPropagation()
      open = false
    } else if (e.key === 'Enter') {
      e.preventDefault()
      e.stopPropagation()
      pick(items[active])
    } else if (e.key === 'Tab') e.preventDefault()
  }
  $effect(() => {
    q
    active = 0
  })
</script>

<!-- the popup doesn't move with the button -->
<svelte:window onresize={leave} onkeydowncapture={onKey} />

<div class="picker" class:field bind:this={picker}>
  <button
    class="pbtn"
    onclick={show}
    aria-haspopup="listbox"
    aria-expanded={open}
    title={value === null ? t('refs.pickerTitleWorkingTree', { prefix }) : t('refs.pickerTitle', { prefix, rev: value || '—' })}
  >
    {#if !field}<span class="dim">{prefix}</span>{/if}
    {#if value === ''}<span class="ellipsis dim grow">{t(scope === 'any' ? 'refs.pickerPlaceholder' : 'refs.chooseBranch')}</span>
    {:else}<span class="ellipsis mono" class:grow={field}>{revLabel(value)}</span>{/if}
    <Caret />
  </button>
  {#if open}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="back" onclick={leave}></div>
    <div class="pop" style="width:{POP_W}px;{place}">
      <input
        bind:this={input}
        type="text"
        placeholder={t(scope === 'any' ? 'refs.pickerPlaceholder' : 'log.filterBranches')}
        bind:value={q}
        spellcheck="false"
      />
      <div class="list" bind:this={list}>
        {#each items as it, i (it.key)}
          <button
            class="item"
            class:active={active === i}
            class:cur={it.value === value}
            disabled={it.disabled}
            onclick={() => pick(it)}
            onmouseenter={() => (active = i)}
          >
            <span class="name ellipsis grow">{it.text}</span>
            <span class="dim hint">{it.hint}</span>
          </button>
        {/each}
        {#if !items.length}<div class="dim pad">{t(scope === 'any' ? 'refs.pickerEmpty' : 'refs.noBranches')}</div>{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .picker {
    min-width: 90px;
    max-width: 260px;
  }
  .picker.field {
    max-width: none;
  }
  .field .pbtn {
    width: 100%;
    text-align: left;
  }
  .pbtn {
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    padding: 2px 8px;
  }
  .back {
    position: fixed;
    inset: 0;
    z-index: 70;
  }
  .pop {
    position: fixed;
    z-index: 71;
    background: var(--raised);
    border: 1px solid var(--border2);
    border-radius: 8px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    padding: 8px;
    gap: 6px;
  }
  input {
    width: 100%;
  }
  .list {
    overflow-y: auto;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    border-radius: 4px;
    padding: 3px 8px;
  }
  .item.cur {
    font-weight: 600;
  }
  .item.active {
    background: var(--accent);
    color: #fff;
  }
  .item.active .dim {
    color: inherit;
  }
  .hint {
    font-size: 11px;
  }
  .pad {
    padding: 10px;
  }
</style>
