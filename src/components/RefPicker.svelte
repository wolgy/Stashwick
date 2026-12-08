<script lang="ts">
  import { tick } from 'svelte'
  import { app, revLabel } from '../lib/store.svelte'
  import { fuzzyMatch } from '../lib/ui'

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
  let q = $state('')
  let active = $state(0)
  let input = $state<HTMLInputElement>()
  let list = $state<HTMLDivElement>()

  type Item = { key: string; value: string | null; text: string; hint: string }
  const items = $derived.by((): Item[] => {
    const lim = q ? 200 : 40
    const bs = app.branches.filter((b) => fuzzyMatch(q, b.name))
    const out: Item[] = []
    if (worktree && fuzzyMatch(q, 'working tree')) out.push({ key: 'wt', value: null, text: 'Working tree', hint: 'uncommitted changes' })
    const locals = bs.filter((b) => b.kind === 'local').sort((a, b) => Number(b.current) - Number(a.current) || b.time - a.time)
    for (const b of locals) out.push({ key: b.full, value: b.name, text: b.name, hint: b.current ? 'current' : 'local' })
    for (const b of bs.filter((b) => b.kind === 'remote').slice(0, lim)) out.push({ key: b.full, value: b.name, text: b.name, hint: 'remote' })
    for (const b of bs.filter((b) => b.kind === 'tag').slice(0, lim)) out.push({ key: b.full, value: b.name, text: b.name, hint: 'tag' })
    // anything else git understands: a hash, HEAD~3, a stash…
    const rev = q.trim()
    if (rev && !out.some((i) => i.value === rev)) {
      const item = { key: 'rev', value: rev, text: rev, hint: 'revision' }
      if (/^[0-9a-f]{4,40}$/i.test(rev) || /[~^@:]/.test(rev) || !out.length) out.unshift(item)
      else out.push(item)
    }
    return out
  })

  async function show() {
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
    if (e.key === 'Escape') {
      e.stopPropagation()
      open = false
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      active = Math.max(0, Math.min(items.length - 1, active + (e.key === 'ArrowDown' ? 1 : -1)))
      tick().then(() => list?.querySelector('.active')?.scrollIntoView({ block: 'nearest' }))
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

<div class="picker">
  <button class="pbtn" onclick={show} title="{prefix}: {value ?? 'the working tree'} — click to change">
    <span class="dim">{prefix}</span>
    <span class="ellipsis mono">{revLabel(value)}</span>
    <span class="dim">▾</span>
  </button>
  {#if open}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="back" onclick={() => (open = false)}></div>
    <div class="pop">
      <input bind:this={input} type="text" placeholder="Branch, tag or revision" bind:value={q} onkeydown={onKey} spellcheck="false" />
      <div class="list" bind:this={list}>
        {#each items as it, i (it.key)}
          <button class="item" class:active={active === i} class:cur={it.value === value} onclick={() => pick(it)} onmouseenter={() => (active = i)}>
            <span class="name ellipsis grow">{it.text}</span>
            <span class="dim hint">{it.hint}</span>
          </button>
        {/each}
        {#if !items.length}<div class="dim pad">Type a branch, tag or revision</div>{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
    min-width: 0;
  }
  .pbtn {
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: 260px;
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
    left: 0;
    width: 360px;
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
