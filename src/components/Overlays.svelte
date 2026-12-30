<script lang="ts">
  import { app, answerDialog, dismissToast, holdToast, toast, type Field, type MenuItem } from '../lib/store.svelte'
  import { copyText } from '../lib/ui'
  import { joinPath, parentDir } from '../lib/paths'
  import Icon from './Icon.svelte'
  import RefPicker from './RefPicker.svelte'
  import { tick } from 'svelte'
  import { open } from '@tauri-apps/plugin-dialog'
  import { t } from '../lib/i18n'

  /** the toast whose text was just copied (its Copy button shows a tick for a moment) */
  let copied = $state<number | null>(null)
  let copiedTimer: ReturnType<typeof setTimeout> | undefined
  async function copyToast(id: number, text: string) {
    if (!(await copyText(text))) return toast('error', t('store.copyToastFailed'))
    copied = id
    clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => (copied = null), 1500)
  }

  let values = $state<Record<string, any>>({})
  let dlgEl = $state<HTMLDivElement>()
  let menuEl = $state<HTMLDivElement>()
  let menuPos = $state({ x: 0, y: 0 })

  $effect(() => {
    const d = app.dialog
    if (!d) return
    const v: Record<string, any> = {}
    for (const f of d.fields ?? []) v[f.key] = f.value ?? (f.type === 'checkbox' ? false : f.type === 'select' ? f.options[0]?.value : '')
    values = v
    browsed = null
    tick().then(() => {
      const el =
        dlgEl?.querySelector<HTMLElement>('input[type=text],input[type=password],input:not([type]),textarea,select,.pbtn') ??
        dlgEl?.querySelector<HTMLElement>('button.ok')
      // a dialog too long for the window starts at its message, not scrolled down to the field
      el?.focus({ preventScroll: true })
      if (el instanceof HTMLInputElement) el.select()
      // a dialog that starts with a branch still to be picked: type at once to search it
      else if (el?.matches('.pbtn') && d.fields?.some((f) => f.type === 'ref' && !v[f.key])) el.click()
    })
  })

  /** the folder picked with Browse… for a folder field with a `name`, and the path made of the two */
  let browsed = $state.raw<{ key: string; name: (values: Record<string, any>) => string; dir: string; path: string } | null>(null)
  $effect(() => {
    if (!browsed || values[browsed.key] !== browsed.path) return
    const path = joinPath(browsed.dir, browsed.name(values))
    if (path === browsed.path) return
    values[browsed.key] = path
    browsed = { ...browsed, path }
  })

  /** the open submenu items, one per menu level (the top menu's first) */
  let openSubs = $state.raw<MenuItem[]>([])
  /** Open `it`'s submenu at `depth` (null: only close deeper ones). */
  const openSub = (depth: number, it: MenuItem | null) => {
    if ((openSubs[depth] ?? null) !== it || openSubs.length > depth + 1)
      openSubs = it ? [...openSubs.slice(0, depth), it] : openSubs.slice(0, depth)
  }
  /** Drop separators at the ends or next to each other (left by items a menu leaves out). */
  function tidy(items: (MenuItem | '-')[]) {
    const out: (MenuItem | '-')[] = []
    for (const it of items) if (it !== '-' || (out.length && out.at(-1) !== '-')) out.push(it)
    if (out.at(-1) === '-') out.pop()
    return out
  }

  $effect(() => {
    const m = app.menu
    openSubs = []
    if (!m) return
    menuPos = { x: m.x, y: m.y }
    tick().then(() => {
      if (!menuEl) return
      const r = menuEl.getBoundingClientRect()
      menuPos = {
        x: Math.max(4, Math.min(m.x, window.innerWidth - r.width - 4)),
        y: m.y + r.height > window.innerHeight ? Math.max(4, m.y - r.height) : m.y,
      }
    })
  })

  /**
   * Place a submenu when it appears: at its item's right, or its left when it goes past the right edge
   * and less so there; then moved as far as needed to be inside the window. Where that puts it over its
   * item, it goes below or above it: it opens on hover, and the click on the item would run what is on top.
   * It is placed in the window, not in the menu it belongs to, which cuts off what is outside it when it
   * scrolls. Focuses its first item when it was opened from the keyboard.
   */
  function placeSub(sub: HTMLElement) {
    const W = window.innerWidth
    const H = window.innerHeight
    const r = sub.getBoundingClientRect()
    const item = sub.parentElement!.getBoundingClientRect()
    const left = item.left - r.width
    const x = item.right + r.width > W - 4 && 4 - left < item.right + r.width - (W - 4) ? left : item.right
    const inside = Math.max(4, Math.min(x, W - 4 - r.width))
    let top = Math.max(4, Math.min(item.top - 5, H - 4 - r.height))
    if (inside < item.right && inside + r.width > item.left) {
      const below = H - 4 - item.bottom
      const above = item.top - 4
      const under = r.height <= below || below >= above
      const height = Math.min(r.height, under ? below : above)
      sub.style.maxHeight = `${height}px`
      top = under ? item.bottom : item.top - height
    }
    sub.style.left = `${inside}px`
    sub.style.top = `${top}px`
    if (sub.parentElement!.contains(document.activeElement)) focusFirst(sub)
  }
  const focusFirst = (sub: Element | null) => sub?.querySelector<HTMLElement>('.item:not(:disabled)')?.focus()
  /** → on an item with a submenu opens it, or moves into it when it is already open */
  function subItemKey(e: KeyboardEvent, depth: number, it: MenuItem) {
    if (e.key !== 'ArrowRight') return
    e.preventDefault()
    if (openSubs[depth] === it) focusFirst((e.currentTarget as HTMLElement).nextElementSibling)
    else openSub(depth, it)
  }
  /** ← or Escape in a submenu closes it (not the whole menu) and goes back to its item */
  function subKey(e: KeyboardEvent, depth: number) {
    if (e.key !== 'ArrowLeft' && e.key !== 'Escape') return
    e.preventDefault()
    e.stopPropagation()
    const parent = (e.currentTarget as HTMLElement).previousElementSibling as HTMLElement | null
    openSub(depth, null)
    parent?.focus()
  }

  async function browse(f: Extract<Field, { type: 'folder' }>) {
    const { key, label: title, name } = f
    const at = name ? parentDir(values[key] || f.placeholder || '') : values[key]
    const dir = await open({ directory: true, title, defaultPath: at || undefined })
    if (!dir || Array.isArray(dir)) return
    const path = name ? joinPath(dir, name(values)) : dir
    values[key] = path
    if (name) browsed = { key, name, dir, path }
  }

  function close(ok: boolean, alt = false) {
    if (!app.dialog) return
    answerDialog(ok ? { ...$state.snapshot(values), ...(alt ? { alt: true } : {}) } : null)
  }
  function onKey(e: KeyboardEvent) {
    if (app.menu && e.key === 'Escape') {
      app.menu = null
      return
    }
    if (!app.dialog) return
    if (e.key === 'Escape') close(false)
    // a focused button (Force Push, Cancel) handles its own Enter
    if (e.key === 'Enter' && !(e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLButtonElement)) {
      e.preventDefault()
      close(true)
    }
  }
</script>

<svelte:window onkeydown={onKey} onblur={() => (app.menu = null)} />

{#if app.menu}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="menu-backdrop"
    onclick={() => (app.menu = null)}
    oncontextmenu={(e) => {
      e.preventDefault()
      app.menu = null
    }}
  ></div>
  <div class="menu" bind:this={menuEl} style="left:{menuPos.x}px;top:{menuPos.y}px">
    {@render menuItems(app.menu.items, 0)}
  </div>
{/if}

<!-- A menu's items at a menu level (0: the top menu). An item with a submenu opens it when it is
     pointed at, clicked or given → (Enter and Space click); pointing at another item closes it. -->
{#snippet menuItems(items: (MenuItem | '-')[], depth: number)}
  {#each tidy(items) as it}
    {#if it === '-'}
      <div class="sep"></div>
    {:else if it.submenu}
      {@const open = !it.disabled && openSubs[depth] === it}
      <div class="has-sub" role="presentation" onpointerenter={() => openSub(depth, it)}>
        <button
          class="item"
          class:open
          disabled={!!it.disabled}
          onclick={() => openSub(depth, it)}
          onkeydown={(e) => subItemKey(e, depth, it)}
        >
          <span class="grow">{it.label}</span>
          <span class="arrow"><Icon name="next" inline /></span>
        </button>
        {#if open}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          {#await it.submenu() then items}<div class="menu sub" {@attach placeSub} onkeydown={(e) => subKey(e, depth)}>
              {@render menuItems(items, depth + 1)}
            </div>
          {:catch err}<div class="menu sub" {@attach placeSub}>
              <button class="item" disabled><span class="grow">{String(err)}</span></button>
            </div>{/await}
        {/if}
      </div>
    {:else}
      <!-- on a wrapper: WebKit fires no pointer events on a disabled button -->
      <div role="presentation" onpointerenter={() => openSub(depth, null)}>
        <button
          class="item"
          class:danger={it.danger}
          disabled={!!it.disabled}
          onclick={() => {
            app.menu = null
            it.action?.()
          }}
        >
          <span class="grow">{it.label}</span>
          {#if it.hint}<span class="hint">{it.hint}</span>{/if}
          {#if it.shortcut}<kbd>{it.shortcut}</kbd>{/if}
        </button>
      </div>
    {/if}
  {/each}
{/snippet}

{#if app.dialog}
  {@const d = app.dialog}
  <div class="backdrop">
    <div class="dialog" bind:this={dlgEl} role="dialog" aria-modal="true">
      <div class="title">{d.title}</div>
      {#if d.message || d.detail || d.fields?.length}
        <!-- scrolls between the title and the buttons, which stay on screen however much there is -->
        <div class="content">
          {#if d.message}<div class="msg">{d.message}</div>{/if}
          {#if d.detail}<pre class="detail mono selectable">{d.detail}</pre>{/if}
          {#each (d.fields ?? []).filter((f) => !f.show || f.show(values)) as f (f.key)}
            <!-- a picker isn't in a <label>: a click in its list would count as one on its button -->
            <svelte:element this={f.type === 'ref' ? 'div' : 'label'} class="field" class:check={f.type === 'checkbox'}>
              {#if f.type === 'checkbox'}
                <input type="checkbox" bind:checked={values[f.key]} />
                <span>{f.label}</span>
              {:else}
                <span class="lbl">{f.label}</span>
                {#if f.type === 'ref'}
                  <RefPicker field prefix={f.label} refs={f.refs} value={values[f.key] ?? ''} onPick={(v) => (values[f.key] = v)} />
                {:else if f.type === 'textarea'}
                  <textarea rows="5" bind:value={values[f.key]} placeholder={f.placeholder}></textarea>
                {:else if f.type === 'folder'}
                  <span class="row folder">
                    <input class="grow" type="text" bind:value={values[f.key]} placeholder={f.placeholder} spellcheck="false" />
                    <button
                      type="button"
                      onclick={(e) => {
                        e.preventDefault()
                        browse(f)
                      }}
                    >
                      {t('common.browse')}
                    </button>
                  </span>
                {:else if f.type === 'select'}
                  <select bind:value={values[f.key]}>
                    {#each f.options as o}<option value={o.value}>{o.label}</option>{/each}
                  </select>
                {:else if f.type === 'password'}
                  <input type="password" bind:value={values[f.key]} placeholder={f.placeholder} autocomplete="off" />
                {:else}
                  <input type="text" bind:value={values[f.key]} placeholder={f.placeholder} spellcheck="false" />
                {/if}
              {/if}
            </svelte:element>
          {/each}
        </div>
      {/if}
      <div class="buttons">
        {#if d.cancel !== null}<button onclick={() => close(false)}>{d.cancel ?? t('common.cancel')}</button>{/if}
        {#if d.alt}<button class={d.alt.danger ? 'danger' : ''} onclick={() => close(true, true)}>{d.alt.label}</button>{/if}
        <button class="ok {d.danger ? 'danger' : 'primary'}" onclick={() => close(true)}>{d.ok ?? t('common.ok')}</button>
      </div>
    </div>
  </div>
{/if}

<div class="toasts">
  {#each [...app.toasts].reverse() as toast (toast.id)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="toast {toast.kind}" onmouseenter={() => holdToast(toast.id, true)} onmouseleave={() => holdToast(toast.id, false)}>
      <span class="text selectable">{toast.text}</span>
      <span class="toast-actions">
        <button
          class="flat"
          onclick={() => copyToast(toast.id, toast.text)}
          title={copied === toast.id ? t('store.toastCopied') : t('store.copyToast')}
        >
          <Icon name={copied === toast.id ? 'check' : 'copy'} />
        </button>
        <button class="flat" onclick={() => dismissToast(toast.id)} title={t('common.close')}><Icon name="close" /></button>
      </span>
    </div>
  {/each}
</div>

<style>
  .menu-backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
  }
  .menu {
    position: fixed;
    z-index: 91;
    /* as wide as its longest item, up to a limit: longer ones (branch names) wrap */
    width: max-content;
    min-width: 200px;
    max-width: min(560px, calc(100vw - 8px));
    max-height: calc(100vh - 8px);
    overflow-y: auto;
    background: var(--raised);
    border: 1px solid var(--border2);
    border-radius: 6px;
    padding: 4px;
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.35);
  }
  .item {
    display: flex;
    width: 100%;
    text-align: left;
    white-space: normal;
    background: none;
    border: none;
    border-radius: 4px;
    padding: 4px 10px;
    gap: 20px;
  }
  .item:hover:not(:disabled) {
    background: var(--accent);
    color: #fff;
  }
  .item.danger {
    color: var(--danger-text);
  }
  .item.danger:hover {
    background: var(--danger);
    color: #fff;
  }
  .item.open {
    background: var(--accent);
    color: #fff;
  }
  .arrow,
  .hint {
    color: var(--fg2);
  }
  .item:is(:hover:not(:disabled), .open) :is(.arrow, .hint, kbd) {
    color: inherit;
  }
  .sep {
    height: 1px;
    background: var(--border2);
    margin: 4px 6px;
  }
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.35);
    z-index: 80;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 12vh;
  }
  .dialog {
    width: 460px;
    max-width: 92vw;
    max-height: 82vh;
    background: var(--panel);
    border: 1px solid var(--border2);
    border-radius: 8px;
    padding: 16px 18px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .title {
    font-weight: 600;
    font-size: 14px;
  }
  .msg {
    color: var(--fg2);
    white-space: pre-wrap;
  }
  .detail {
    max-height: 220px;
    overflow: auto;
    background: var(--bg2);
    border: 1px solid var(--border2);
    border-radius: 4px;
    padding: 6px 8px;
    margin: 0;
    white-space: pre-wrap;
  }
  .content {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    overflow-y: auto;
    /* room for the focus ring, which the scroll container would clip */
    margin: -2px;
    padding: 2px;
  }
  /* it scrolls rather than squeeze what is in it */
  .content > * {
    flex: none;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .field.check {
    flex-direction: row;
    align-items: center;
    gap: 6px;
  }
  .folder {
    gap: 6px;
  }
  .lbl {
    color: var(--fg2);
    font-size: 12px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }
  .toasts {
    position: fixed;
    right: 0;
    bottom: 8px;
    /* room for the toasts' shadows, which the scroll container would clip; clicks go through it */
    padding: 10px 14px 26px 20px;
    pointer-events: none;
    z-index: 100;
    display: flex;
    flex-direction: column-reverse;
    gap: 8px;
    max-width: 474px;
    max-height: calc(100vh - 8px);
    overflow-y: auto;
  }
  .toast {
    pointer-events: auto;
    flex: none;
    display: flex;
    align-items: flex-start;
    gap: 6px;
    background: var(--raised);
    border: 1px solid var(--border2);
    border-left: 4px solid var(--accent);
    border-radius: 6px;
    padding: 8px 12px;
    white-space: pre-wrap;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.3);
    max-height: 240px;
    overflow: auto;
    font-size: 12px;
  }
  .toast .text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .toast-actions {
    display: flex;
    gap: 2px;
    margin: -4px -6px -4px 0;
    position: sticky;
    top: 0;
    --icon-size: 14px;
  }
  .toast-actions button {
    padding: 2px 4px;
  }
  .toast.error {
    border-left-color: var(--danger);
  }
  .toast.success {
    border-left-color: var(--ok);
  }
</style>
