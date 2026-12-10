<script lang="ts">
  import { api, type Remote } from '../lib/api'
  import { app, repo, showMenu } from '../lib/store.svelte'
  import { addRemote, renameRemote, removeRemote, editRemoteUrls } from '../lib/actions'
  import { copyText } from '../lib/ui'
  import Panel from './Panel.svelte'

  let remoteList = $state<Remote[] | null>(null)
  let remoteError = $state('')
  /** bumped after a remote action of this panel: a new remote or URL moves no ref */
  let remotesEdited = $state(0)
  const edited = (p: Promise<unknown>) => p.finally(() => remotesEdited++)
  $effect(() => {
    if (repo()) {
      app.refsToken
      remotesEdited
      api.remoteList(repo()!)
        .then((l) => ((remoteList = l), (remoteError = '')))
        .catch((e) => ((remoteList = []), (remoteError = String(e))))
    }
  })
  function remoteMenu(e: MouseEvent, rm: Remote) {
    showMenu(e, [
      { label: 'Change URL…', action: () => edited(editRemoteUrls(rm)) },
      { label: 'Rename…', action: () => edited(renameRemote(rm)) },
      { label: 'Copy URL', disabled: !rm.urls.length, action: () => copyText(rm.urls[0]) },
      '-',
      { label: 'Remove…', danger: true, action: () => edited(removeRemote(rm)) },
    ])
  }
</script>

<Panel title="Remotes" size="wide" onclose={() => (app.remotesOpen = false)}>
  {#snippet actions()}<button onclick={() => edited(addRemote())}>Add Remote…</button>{/snippet}
  <div class="body">
    {#if remoteError}<div class="empty err">{remoteError}</div>{/if}
    {#each remoteList ?? [] as rm (rm.name)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="srow row wrow" oncontextmenu={(e) => remoteMenu(e, rm)} ondblclick={() => edited(editRemoteUrls(rm))}>
        <div class="grow wmain">
          <b class="ellipsis">{rm.name}</b>
          {#each rm.urls as u}<div class="small mono ellipsis selectable" title={u}><span class="dim">fetch</span> {u}</div>{/each}
          {#each rm.pushUrls.length ? rm.pushUrls : rm.urls as u}<div class="small mono ellipsis selectable" title={u}><span class="dim">push&nbsp;</span> {u}</div>{/each}
          {#if !rm.urls.length}<div class="small dim">no URL</div>{/if}
        </div>
        <button onclick={() => edited(editRemoteUrls(rm))} title="Change the fetch / push URL">Edit…</button>
        <button class="flat" onclick={(e) => remoteMenu(e, rm)} title="More">⋯</button>
      </div>
    {:else}
      {#if !remoteError}<div class="empty">{remoteList ? 'No remotes. Add one to push and pull.' : 'Loading…'}</div>{/if}
    {/each}
    <div class="dim small hintline">Double-click to change the URL, right-click to rename or remove. Removing a remote never changes anything on the server.</div>
  </div>
</Panel>
