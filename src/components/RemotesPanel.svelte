<script lang="ts">
  import Icon from './Icon.svelte'
  import { api, type Remote } from '../lib/api'
  import { app, repo, showMenu } from '../lib/store.svelte'
  import { addRemote, renameRemote, removeRemote, editRemoteUrls } from '../lib/actions'
  import { copyText } from '../lib/ui'
  import Panel from './Panel.svelte'
  import { t } from '../lib/i18n'

  let remoteList = $state<Remote[] | null>(null)
  let remoteError = $state('')
  /** bumped after a remote action of this panel: a new remote or URL moves no ref */
  let remotesEdited = $state(0)
  const edited = (p: Promise<unknown>) => p.finally(() => remotesEdited++)
  $effect(() => {
    if (repo()) {
      app.refsToken
      remotesEdited
      api
        .remoteList(repo()!)
        .then((l) => ((remoteList = l), (remoteError = '')))
        .catch((e) => ((remoteList = []), (remoteError = String(e))))
    }
  })
  function remoteMenu(e: MouseEvent, rm: Remote) {
    showMenu(e, [
      { label: t('panels.changeUrl'), action: () => edited(editRemoteUrls(rm)) },
      { label: t('panels.renameRemote'), action: () => edited(renameRemote(rm)) },
      { label: t('panels.copyUrl'), disabled: !rm.urls.length, action: () => copyText(rm.urls[0]) },
      '-',
      { label: t('panels.removeRemote'), danger: true, action: () => edited(removeRemote(rm)) },
    ])
  }
</script>

<Panel title={t('panels.remotesTitle')} size="wide" onclose={() => (app.remotesOpen = false)}>
  {#snippet actions()}<button onclick={() => edited(addRemote())}>{t('panels.addRemote')}</button>{/snippet}
  <div class="body">
    {#if remoteError}<div class="empty err">{remoteError}</div>{/if}
    {#each remoteList ?? [] as rm (rm.name)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="srow row wrow" oncontextmenu={(e) => remoteMenu(e, rm)} ondblclick={() => edited(editRemoteUrls(rm))}>
        <div class="grow wmain">
          <b class="ellipsis">{rm.name}</b>
          {#each rm.urls as u}<div class="small mono ellipsis selectable" title={u}><span class="dim">fetch</span> {u}</div>{/each}
          {#each rm.pushUrls.length ? rm.pushUrls : rm.urls as u}<div class="small mono ellipsis selectable" title={u}>
              <span class="dim">push&nbsp;</span>
              {u}
            </div>{/each}
          {#if !rm.urls.length}<div class="small dim">{t('panels.noUrl')}</div>{/if}
        </div>
        <button onclick={() => edited(editRemoteUrls(rm))} title={t('panels.editRemoteTooltip')}>{t('panels.editRemote')}</button>
        <button class="flat" onclick={(e) => remoteMenu(e, rm)} title={t('panels.more')}><Icon name="more" /></button>
      </div>
    {:else}
      {#if !remoteError}<div class="empty">{remoteList ? t('panels.noRemotes') : t('common.loading')}</div>{/if}
    {/each}
    <div class="dim small hintline">{t('panels.remotesHint')}</div>
  </div>
</Panel>
