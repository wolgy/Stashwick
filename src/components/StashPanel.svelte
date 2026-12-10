<script lang="ts">
  import { api, type StashAction, type StashEntry } from '../lib/api'
  import { app, repo, op, confirm } from '../lib/store.svelte'
  import { stashChanges } from '../lib/actions'
  import { fmtDate } from '../lib/ui'
  import Panel from './Panel.svelte'

  let stashes = $state<StashEntry[]>([])
  let stashError = $state('')
  /** bumped after Pop / Drop here: below the latest stash they leave refs/stash as it is */
  let stashesEdited = $state(0)
  $effect(() => {
    if (repo()) {
      app.refsToken
      stashesEdited
      api.stashList(repo()!)
        .then((s) => ((stashes = s), (stashError = '')))
        .catch((e) => ((stashes = []), (stashError = String(e))))
    }
  })
  async function stashAct(action: StashAction, s: StashEntry) {
    if (action === 'drop' && !(await confirm('Drop Stash', `Delete ${s.ref} "${s.message}"? This cannot be undone.`, 'Drop', true))) return
    await op(`Stash ${action} ${s.ref}`, (r) => api.stashAction(r, action, s.ref))
    if (action !== 'apply') stashesEdited++
  }
</script>

<Panel title="Stashes" onclose={() => (app.stashOpen = false)}>
  {#snippet actions()}<button onclick={stashChanges}>Stash Changes…</button>{/snippet}
  <div class="body">
    {#if stashError}<div class="empty err">{stashError}</div>{/if}
    {#each stashes as s (s.ref)}
      <div class="srow row">
        <span class="mono dim">{s.ref}</span>
        <span class="grow ellipsis" title={s.message}>{s.message}</span>
        <span class="dim small">{fmtDate(s.time)}</span>
        <button onclick={() => stashAct('pop', s)} title="Apply and remove">Pop</button>
        <button onclick={() => stashAct('apply', s)} title="Apply, keep the stash">Apply</button>
        <button class="flat" onclick={() => stashAct('drop', s)} title="Delete">🗑</button>
      </div>
    {:else}
      {#if !stashError}<div class="empty">No stashes</div>{/if}
    {/each}
  </div>
</Panel>
