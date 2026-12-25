<script lang="ts" module>
  /** where the folder icon starts (px): the caret and the row's gap. Files are indented by it, to line up with the icon. */
  export const FOLDER_INDENT = 16
</script>

<script lang="ts">
  import Caret from './Caret.svelte'
  import Icon from './Icon.svelte'

  /** The start of a folder's row in a tree (branches, changed files), a flex row with a gap of 4px: caret, folder and name. */
  let { open, name }: { open: boolean; name: string } = $props()
</script>

<Caret {open} />
<span class="folder-icon"><Icon name={open ? 'folderOpen' : 'folder'} /></span>
<span class="ellipsis">{name}</span>

<style>
  .folder-icon {
    display: flex;
    flex: none;
    /* quieter than the name */
    color: var(--fg2);
    --icon-size: 15px;
  }
</style>
