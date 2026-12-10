<script lang="ts">
  // The panels opened from the toolbar, the sidebar and the menus; each loads its data while open.
  import { app } from '../lib/store.svelte'
  import StashPanel from './StashPanel.svelte'
  import WorktreesPanel from './WorktreesPanel.svelte'
  import RemotesPanel from './RemotesPanel.svelte'
  import SettingsPanel from './SettingsPanel.svelte'
  import ConsolePanel from './ConsolePanel.svelte'
</script>

{#if app.stashOpen}<StashPanel />{/if}
{#if app.worktreesOpen}<WorktreesPanel />{/if}
{#if app.remotesOpen}<RemotesPanel />{/if}
{#if app.settingsOpen}<SettingsPanel />{/if}
{#if app.consoleOpen}<ConsolePanel />{/if}
