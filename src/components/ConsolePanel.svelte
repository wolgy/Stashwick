<script lang="ts">
  import Icon from './Icon.svelte'
  import { app } from '../lib/store.svelte'
  import { formatLocale, t } from '../lib/i18n'
</script>

<div class="console">
  <div class="head row">
    <b class="grow">{t('panels.consoleTitle')}</b>
    <button class="flat" onclick={() => (app.console = [])}>{t('panels.clearConsole')}</button>
    <button class="flat" onclick={() => (app.consoleOpen = false)} title={t('common.close')}><Icon name="close" /></button>
  </div>
  <div class="cbody mono selectable">
    {#each app.console as c (c.id)}
      <div class="centry" class:fail={!c.ok}>
        <div>
          <span class="dim">{new Date(c.time).toLocaleTimeString(formatLocale())}</span> <b>{c.title}</b> <span class="dim">{c.repo}</span>
        </div>
        {#if c.output}<pre>{c.output}</pre>{/if}
      </div>
    {:else}
      <div class="dim">{t('panels.noOperations')}</div>
    {/each}
  </div>
</div>

<style>
  .console {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 24px;
    height: 34vh;
    z-index: 50;
    background: var(--panel);
    border-top: 1px solid var(--border2);
    display: flex;
    flex-direction: column;
    box-shadow: 0 -6px 20px rgba(0, 0, 0, 0.25);
  }
  .head {
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }
  .cbody {
    flex: 1;
    overflow-y: auto;
    padding: 6px 12px;
  }
  .centry {
    padding: 4px 0;
    border-bottom: 1px solid var(--border);
  }
  .centry.fail b {
    color: var(--danger-text);
  }
  .centry pre {
    margin: 2px 0 0;
    white-space: pre-wrap;
    color: var(--fg2);
  }
</style>
