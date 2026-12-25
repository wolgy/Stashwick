<script lang="ts">
  import Icon from './Icon.svelte'

  /** The caret of a row that folds (▸ closed, ▾ open), or of a button that opens a list (always open). */
  let { open = true }: { open?: boolean } = $props()
</script>

<span class="caret"><Icon name={open ? 'down' : 'next'} /></span>

<style>
  .caret {
    display: flex;
    flex: none;
    color: var(--fg3);
    --icon-size: 12px;
    /* as strong as the larger icons' */
    --icon-stroke: 2.4;
  }
</style>
