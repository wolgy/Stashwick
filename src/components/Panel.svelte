<script lang="ts">
  import Icon from './Icon.svelte'
  import { t } from '../lib/i18n'
  import type { Snippet } from 'svelte'

  /** A modal panel (Stashes, Worktrees, Remotes, Settings): backdrop, title bar with `actions` and a close button, then `children`. */
  let {
    title,
    size = 'normal',
    onclose,
    actions,
    children,
  }: { title: string; size?: 'normal' | 'wide' | 'narrow'; onclose: () => void; actions?: Snippet; children: Snippet } = $props()
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="back" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="panel" class:wide={size === 'wide'} class:narrow={size === 'narrow'}>
    <div class="head row">
      <b class="grow">{title}</b>
      {@render actions?.()}
      <button class="flat" onclick={onclose} title={t('common.close')}><Icon name="close" /></button>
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
