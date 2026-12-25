<script lang="ts">
  import Caret from './Caret.svelte'
  import { tick } from 'svelte'
  import { app } from '../lib/store.svelte'
  import { fuzzyMatch, filterRefs, listNav, revLabel } from '../lib/ui'
  import { t } from '../lib/i18n'

  // Pick a branch, tag or any revision for one side of a comparison (same fuzzy search as the
  // Branches popup). With `worktree`, "Working tree" (null) can be picked too.
  let {
    value,
    prefix,
    worktree = false,
    onPick,
  }: {
    value: string | null
    prefix: string
    worktree?: boolean
    onPick: (v: string | null) => void
  } = $props()

  let open = $state(false)
  let picker = $state<HTMLDivElement>()
  /** how far the popup starts left of the button, so that it stays inside the window */
  let shift = $state(0)
  const POP_W = 360
  let q = $state('')
  let active = $state(0)
  let input = $state<HTMLInputElement>()
  let list = $state<HTMLDivElement>()

  type Item = { key: string; value: string | null; text: string; hint: string }
  const items = $derived.by((): Item[] => {
    const refs = filterRefs(app.branches, q)
    const out: Item[] = []
    if (worktree && (fuzzyMatch(q, 'working tree') || fuzzyMatch(q, t('common.workingTree'))))
      out.push({ key: 'wt', value: null, text: t('common.workingTree'), hint: t('refs.hintWorkingTree') })
    for (const b of refs.locals)
      out.push({ key: b.full, value: b.name, text: b.name, hint: b.current ? t('refs.hintCurrent') : t('refs.hintLocal') })
    for (const b of refs.remotes) out.push({ key: b.full, value: b.name, text: b.name, hint: t('refs.hintRemote') })
    for (const b of refs.tags) out.push({ key: b.full, value: b.name, text: b.name, hint: t('refs.hintTag') })
    // anything else git understands: a hash, HEAD~3, a stash…
    const rev = q.trim()
    if (rev && !out.some((i) => i.value === rev)) {
      const item = { key: 'rev', value: rev, text: rev, hint: t('refs.hintRevision') }
      if (/^[0-9a-f]{4,40}$/i.test(rev) || /[~^@:]/.test(rev) || !out.length) out.unshift(item)
      else out.push(item)
    }
    return out
  })

  async function show() {
    shift = Math.max(0, picker!.getBoundingClientRect().left + POP_W + 8 - window.innerWidth)
    open = true
    q = ''
    active = 0
    await tick()
    input?.focus()
  }
  function pick(i: Item | undefined) {
    if (!i) return
    open = false
    if (i.value !== value) onPick(i.value)
  }
  function onKey(e: KeyboardEvent) {
    const n = listNav(e, active, items.length)
    if (n !== null) {
      active = n
      tick().then(() => list?.querySelector('.active')?.scrollIntoView({ block: 'nearest' }))
    } else if (e.key === 'Escape') {
      e.stopPropagation()
      open = false
    } else if (e.key === 'Enter') {
      e.preventDefault()
      pick(items[active])
    }
  }
  $effect(() => {
    q
    active = 0
  })
</script>

<div class="picker" bind:this={picker}>
  <button
    class="pbtn"
    onclick={show}
    title={value === null ? t('refs.pickerTitleWorkingTree', { prefix }) : t('refs.pickerTitle', { prefix, rev: value })}
  >
    <span class="dim">{prefix}</span>
    <span class="ellipsis mono">{revLabel(value)}</span>
    <Caret />
  </button>
  {#if open}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="back" onclick={() => (open = false)}></div>
    <div class="pop" style="width:{POP_W}px;left:{-shift}px">
      <input bind:this={input} type="text" placeholder={t('refs.pickerPlaceholder')} bind:value={q} onkeydown={onKey} spellcheck="false" />
      <div class="list" bind:this={list}>
        {#each items as it, i (it.key)}
          <button
            class="item"
            class:active={active === i}
            class:cur={it.value === value}
            onclick={() => pick(it)}
            onmouseenter={() => (active = i)}
          >
            <span class="name ellipsis grow">{it.text}</span>
            <span class="dim hint">{it.hint}</span>
          </button>
        {/each}
        {#if !items.length}<div class="dim pad">{t('refs.pickerEmpty')}</div>{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
    min-width: 90px;
    max-width: 260px;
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
    position: absolute;
    top: calc(100% + 4px);
    max-height: 60vh;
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
    color: #ffffffbb;
  }
  .hint {
    font-size: 11px;
  }
  .pad {
    padding: 10px;
  }
</style>
