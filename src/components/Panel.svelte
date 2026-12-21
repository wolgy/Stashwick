<script lang="ts">
  import Icon from './Icon.svelte'
  import { t } from '../lib/i18n'
  import type { Snippet } from 'svelte'

  /**
   * A modal panel (Stashes, Worktrees, Remotes, Settings, Interactive rebase): backdrop, title bar
   * with `actions` and a close button, then `children`.
   * `title`: plain text, also the dialog's accessible name; `heading`: richer markup shown instead.
   * `closeDisabled`: the close button is disabled (e.g. while an operation runs).
   * `backdropCloses`: a click on the backdrop (pressed and released there) closes the panel; off
   * where that would lose edits.
   */
  let {
    title,
    heading,
    size = 'normal',
    onclose,
    closeDisabled = false,
    backdropCloses = true,
    actions,
    children,
  }: {
    title: string
    heading?: Snippet
    /** huge: a file list and a diff side by side (a stash's content) */
    size?: 'normal' | 'wide' | 'narrow' | 'large' | 'huge'
    onclose: () => void
    closeDisabled?: boolean
    backdropCloses?: boolean
    actions?: Snippet
    children: Snippet
  } = $props()

  // a press that starts inside the panel (selecting text, dragging) and ends on the backdrop is no click on it
  let downOnBackdrop = false
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="back"
  onpointerdown={(e) => (downOnBackdrop = e.target === e.currentTarget)}
  onclick={(e) => backdropCloses && downOnBackdrop && e.target === e.currentTarget && onclose()}
>
  <div
    class="panel"
    class:wide={size === 'wide'}
    class:narrow={size === 'narrow'}
    class:large={size === 'large'}
    class:huge={size === 'huge'}
    role="dialog"
    aria-modal="true"
    aria-label={title}
  >
    <div class="head row">
      <b class="grow ellipsis">
        {#if heading}{@render heading()}{:else}{title}{/if}
      </b>
      {@render actions?.()}
      <button class="flat" disabled={closeDisabled} onclick={onclose} title={t('common.close')}><Icon name="close" /></button>
    </div>
    {@render children()}
  </div>
</div>

<style>
  .back {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.35);
    z-index: 60;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 10vh;
  }
  .panel {
    width: 680px;
    max-width: 94vw;
    max-height: 72vh;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border: 1px solid var(--border2);
    border-radius: 8px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.45);
  }
  .panel.wide {
    width: 760px;
  }
  .panel.narrow {
    width: 480px;
  }
  .panel.large {
    width: 880px;
    max-height: 86vh;
  }
  .panel.huge {
    width: 1240px;
    height: 84vh;
    max-height: 84vh;
  }
  .head {
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  /* the list rows the panels share */
  .panel :global(.body) {
    overflow-y: auto;
    padding: 6px 0;
    min-height: 80px;
  }
  .panel :global(.srow) {
    padding: 4px 12px;
  }
  .panel :global(.srow:hover) {
    background: var(--hover);
  }
  .panel :global(.srow button) {
    padding: 1px 8px;
    font-size: 12px;
  }
  .panel :global(.wrow) {
    gap: 6px;
    padding: 6px 12px;
  }
  .panel :global(.wmain) {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .panel :global(.small) {
    font-size: 11.5px;
  }
  .panel :global(.hintline) {
    padding: 8px 12px 4px;
  }
</style>
