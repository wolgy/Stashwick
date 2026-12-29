<script lang="ts">
  import Icon from './Icon.svelte'
  import { app, showMenu, copyName } from '../lib/store.svelte'
  import type { BranchInfo } from '../lib/api'
  import { newBranch, checkoutRevision, checkout, checkoutTag, otherWorktree, compareBranches } from '../lib/actions'
  import { branchMenuItems, tagMenuItems } from '../lib/menus'
  import { newWorktree } from '../lib/worktreeActions'
  import { filterRefs, listNav, fmtDate, short, isCopyKey } from '../lib/ui'
  import { tick } from 'svelte'
  import { t } from '../lib/i18n'

  let q = $state('')
  let input = $state<HTMLInputElement>()
  let active = $state(0)

  $effect(() => {
    if (app.branchesOpen) {
      q = ''
      active = 0
      tick().then(() => input?.focus())
    }
  })
  // tags come with the branches, newest first (a tag's hash is the commit it points to)
  const { locals, remotes, tags } = $derived(filterRefs(app.branches, q))
  const all = $derived([...locals, ...remotes, ...tags])
  const isTag = (x: BranchInfo) => x.kind === 'tag'

  function close() {
    app.branchesOpen = false
  }
  function openMenu(b: BranchInfo, e: MouseEvent) {
    close()
    showMenu(e, isTag(b) ? tagMenuItems(b) : branchMenuItems(b))
  }
  function onKey(e: KeyboardEvent) {
    const n = listNav(e, active, all.length)
    if (n !== null) active = n
    else if (e.key === 'Escape') close()
    // ⌘C copies the highlighted name, unless text in the search box is selected
    else if (isCopyKey(e) && all[active] && input?.selectionStart === input?.selectionEnd) {
      e.preventDefault()
      copyName(all[active].name)
      close()
    } else if (e.key === 'Enter' && all[active]) {
      const b = all[active]
      close()
      if (isTag(b)) checkoutTag(b)
      else if (!b.current) checkout(b)
    }
  }
  $effect(() => {
    q
    active = 0
  })
</script>

{#if app.branchesOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="back" onclick={close}></div>
  <div class="popup">
    <input bind:this={input} type="text" placeholder={t('refs.searchPlaceholder')} bind:value={q} onkeydown={onKey} spellcheck="false" />
    <div class="list">
      {#if !q}
        <button
          class="item act"
          onclick={() => {
            close()
            newBranch()
          }}
        >
          <Icon name="plus" inline />
          {t('refs.newBranch')}
        </button>
        <button
          class="item act"
          onclick={() => {
            close()
            checkoutRevision()
          }}
        >
          <Icon name="tag" inline />
          {t('refs.checkoutTagOrRevision')}
        </button>
        <button
          class="item act"
          onclick={() => {
            close()
            compareBranches()
          }}
        >
          <Icon name="swap" inline />
          {t('refs.compareBranches')}
        </button>
        <button
          class="item act"
          onclick={() => {
            close()
            newWorktree()
          }}
        >
          <Icon name="worktree" inline />
          {t('refs.newWorktree')}
        </button>
        <button
          class="item act"
          onclick={() => {
            close()
            app.worktreesOpen = true
          }}
        >
          <Icon name="worktree" inline />
          {t('refs.manageWorktrees')}
        </button>
        <button
          class="item act"
          onclick={() => {
            close()
            app.remotesOpen = true
          }}
        >
          <Icon name="remote" inline />
          {t('refs.manageRemotes')}
        </button>
      {/if}
      {#if locals.length}<div class="section-title">{t('refs.local')}</div>{/if}
      {#each locals as b, i (b.full)}
        <button class="item" class:active={active === i} onclick={(e) => openMenu(b, e)} onmouseenter={() => (active = i)}>
          <span class="star">{b.current ? '◆' : ''}</span>
          <span class="name ellipsis grow" class:cur={b.current}>{b.name}</span>
          {#if otherWorktree(b)}<span class="ab" title={t('refs.checkedOutInWorktree', { worktree: b.worktree ?? '' })}>
              <Icon name="worktree" inline />
              {t('refs.worktree')}
            </span>{/if}
          {#if b.ahead}<span class="ab">↑{b.ahead}</span>{/if}
          {#if b.behind}<span class="ab">↓{b.behind}</span>{/if}
          {#if b.upstream}<span class="dim up ellipsis">{b.gone ? t('refs.upstreamGone') : b.upstream}</span>{/if}
          <span class="chev">›</span>
        </button>
      {/each}
      {#if remotes.length}<div class="section-title">{t('refs.remote')}</div>{/if}
      {#each remotes as b, i (b.full)}
        <button
          class="item"
          class:active={active === locals.length + i}
          onclick={(e) => openMenu(b, e)}
          onmouseenter={() => (active = locals.length + i)}
          title={fmtDate(b.time)}
        >
          <span class="star"></span>
          <span class="name ellipsis grow">{b.name}</span>
          <span class="chev">›</span>
        </button>
      {/each}
      {#if tags.length}<div class="section-title">{t('refs.tags')}</div>{/if}
      {#each tags as tag, i (tag.name)}
        {@const n = locals.length + remotes.length + i}
        <button
          class="item"
          class:active={active === n}
          onclick={(e) => openMenu(tag, e)}
          onmouseenter={() => (active = n)}
          title={t(tag.annotated ? 'refs.annotatedTagOn' : 'refs.lightweightTagOn', { hash: short(tag.hash), subject: tag.subject ?? '' })}
        >
          <span class="star"></span>
          <span class="name ellipsis grow">{tag.name}</span>
          {#if tag.annotated}<span class="ab dim" title={t('refs.annotatedTag')}>{t('refs.annotated')}</span>{/if}
          <span class="dim mono ab">{short(tag.hash)}</span>
          <span class="dim up ellipsis">{fmtDate(tag.time)}</span>
          <span class="chev">›</span>
        </button>
      {/each}
      {#if !all.length}<div class="dim pad">{t('refs.noMatch', { query: q })}</div>{/if}
    </div>
  </div>
{/if}

<style>
  .back {
    position: fixed;
    inset: 0;
    z-index: 70;
  }
  .popup {
    position: fixed;
    top: 44px;
    left: 50%;
    transform: translateX(-50%);
    width: 480px;
    max-height: 70vh;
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
  .item.active,
  .item:hover {
    background: var(--accent);
    color: #fff;
  }
  .item.active :is(.dim, .star, .chev),
  .item:hover :is(.dim, .star, .chev) {
    color: #ffffffbb;
  }
  .act {
    color: var(--fg2);
  }
  .star {
    width: 12px;
    color: var(--warn);
    font-size: 10px;
  }
  .cur {
    font-weight: 600;
  }
  .ab {
    font-size: 11px;
  }
  .up {
    font-size: 11px;
    max-width: 150px;
  }
  .chev {
    color: var(--fg3);
  }
  .pad {
    padding: 10px;
  }
</style>
