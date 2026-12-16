<script lang="ts">
  import Icon from './Icon.svelte'
  import { api, type StashAction, type StashEntry } from '../lib/api'
  import { app, repo, op, confirm } from '../lib/store.svelte'
  import { stashChanges } from '../lib/actions'
  import { fmtDate } from '../lib/ui'
  import Panel from './Panel.svelte'
  import { t } from '../lib/i18n'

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
    if (action === 'drop' && !(await confirm(t('panels.dropStashTitle'), t('panels.dropStashConfirm', { ref: s.ref, message: s.message }), t('panels.dropStashOk'), true))) return
    const title = { pop: t('panels.stashPopOp', { ref: s.ref }), apply: t('panels.stashApplyOp', { ref: s.ref }), drop: t('panels.stashDropOp', { ref: s.ref }) }[action]
    await op(title, (r) => api.stashAction(r, action, s.ref))
    if (action !== 'apply') stashesEdited++
  }
</script>

<Panel title={t('panels.stashesTitle')} onclose={() => (app.stashOpen = false)}>
  {#snippet actions()}<button onclick={stashChanges}>{t('panels.stashChanges')}</button>{/snippet}
  <div class="body">
    {#if stashError}<div class="empty err">{stashError}</div>{/if}
    {#each stashes as s (s.ref)}
      <div class="srow row">
        <span class="mono dim">{s.ref}</span>
        <span class="grow ellipsis" title={s.message}>{s.message}</span>
        <span class="dim small">{fmtDate(s.time)}</span>
        <button onclick={() => stashAct('pop', s)} title={t('panels.stashPopTooltip')}>{t('panels.stashPop')}</button>
        <button onclick={() => stashAct('apply', s)} title={t('panels.stashApplyTooltip')}>{t('common.apply')}</button>
        <button class="flat" onclick={() => stashAct('drop', s)} title={t('panels.stashDeleteTooltip')}><Icon name="trash" /></button>
      </div>
    {:else}
      {#if !stashError}<div class="empty">{t('panels.noStashes')}</div>{/if}
    {/each}
  </div>
</Panel>
