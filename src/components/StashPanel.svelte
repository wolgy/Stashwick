<script lang="ts">
  import Icon from './Icon.svelte'
  import { untrack } from 'svelte'
  import { api, noteDiff, type ChangedFile, type FileDiff, type StashAction, type StashContent, type StashEntry } from '../lib/api'
  import { app, repo, op, confirm, dialog } from '../lib/store.svelte'
  import { stashChanges } from '../lib/actions'
  import { fmtDate, short, splitter } from '../lib/ui'
  import { fileLabel } from '../lib/paths'
  import { resizable } from '../lib/resizable.svelte'
  import Panel from './Panel.svelte'
  import ChangedFiles from './ChangedFiles.svelte'
  import DiffView from './DiffView.svelte'
  import { t } from '../lib/i18n'
  import { newest } from '../lib/newest'

  const filesPane = resizable('stash.files', 300, 180, 700)

  let stashes = $state<StashEntry[]>([])
  let stashError = $state('')
  /** bumped after Pop / Drop here: below the latest stash they leave refs/stash as it is */
  let stashesEdited = $state(0)
  $effect(() => {
    if (repo()) {
      app.refsToken
      stashesEdited
      api
        .stashList(repo()!)
        .then((s) => {
          stashes = s
          stashError = ''
        })
        .catch((e) => {
          stashes = []
          stashError = String(e)
        })
    }
  })
  async function stashAct(action: StashAction, s: StashEntry) {
    if (
      action === 'drop' &&
      !(await confirm(
        t('panels.dropStashTitle'),
        t('panels.dropStashConfirm', { ref: s.ref, message: s.message }),
        t('panels.dropStashOk'),
        true,
      ))
    )
      return
    const title = {
      pop: t('panels.stashPopOp', { ref: s.ref }),
      apply: t('panels.stashApplyOp', { ref: s.ref }),
      drop: t('panels.stashDropOp', { ref: s.ref }),
    }[action]
    await op(title, (r) => api.stashAction(r, action, s.hash))
    if (action !== 'apply') stashesEdited++
  }
  /** git stash branch: for a stash that no longer applies to the current branch */
  async function stashBranch(s: StashEntry) {
    const r = await dialog({
      title: t('panels.stashBranchTitle', { ref: s.ref }),
      message: t('panels.stashBranchHelp'),
      fields: [{ key: 'name', label: t('actions.branchName'), type: 'text', placeholder: 'wip/…' }],
      ok: t('panels.stashBranchOk'),
    })
    const name = r?.name?.trim()
    if (!name) return
    await op(t('panels.stashBranchOp', { ref: s.ref, branch: name }), (x) => api.stashBranch(x, s.hash, name), {
      success: t('panels.stashBranchDone', { branch: name }),
    })
    stashesEdited++
  }

  // ───── one stash's content: its files, and the diff of the one picked ─────
  /** the stash shown, by its commit (its stash@{n} shifts as stashes come and go) and repository */
  let opened = $state<{ repo: string; hash: string } | null>(null)
  /** the open stash as listed now; null once it is popped or dropped, or in another repository */
  const open = $derived(opened && opened.repo === repo() ? (stashes.find((s) => s.hash === opened!.hash) ?? null) : null)
  let content = $state.raw<StashContent | null>(null)
  let contentError = $state('')
  let file = $state<ChangedFile | null>(null)
  let diff = $state.raw<FileDiff | null>(null)

  // gone (popped, dropped, another repository, or the list failed): back to the list, for good
  $effect(() => {
    if (opened && !open) opened = null
  })

  // a stash is never changed, only removed: its content is read once
  const contentLoad = newest()
  $effect(() => {
    const o = opened
    content = null
    contentError = ''
    file = null
    diff = null
    if (!o) return
    contentLoad.run(
      api.stashContent(o.repo, o.hash),
      (c) => {
        content = c
        if (c.files.length) openFile(c.files[0])
      },
      (e) => (contentError = String(e)),
    )
  })

  const diffLoad = newest()
  async function openFile(f: ChangedFile) {
    const o = opened
    if (!o) return
    file = f
    diff = null
    await diffLoad.run(
      api.stashFileDiff(o.repo, o.hash, f.path, f.origPath, app.config.settings.ignoreWhitespace),
      (d) => (diff = d),
      (e) => (diff = noteDiff(String(e))),
    )
  }
  // Ignore Whitespace was switched: the file shown is read again
  $effect(() => {
    app.config.settings.ignoreWhitespace
    untrack(() => file && openFile(file))
  })
</script>

{#snippet stashButtons(s: StashEntry)}
  <button onclick={() => stashAct('pop', s)} title={t('panels.stashPopTooltip')}>{t('panels.stashPop')}</button>
  <button onclick={() => stashAct('apply', s)} title={t('panels.stashApplyTooltip')}>{t('common.apply')}</button>
  <button class="flat" onclick={() => stashAct('drop', s)} title={t('panels.stashDeleteTooltip')}><Icon name="trash" /></button>
{/snippet}

<Panel
  title={open ? `${open.ref}: ${open.message}` : t('panels.stashesTitle')}
  size={open ? 'huge' : 'normal'}
  onclose={() => (app.stashOpen = false)}
>
  {#snippet heading()}
    {#if open}
      <button class="flat back-btn" onclick={() => (opened = null)} title={t('panels.stashBackTooltip')}><Icon name="previous" /></button>
      <span class="mono dim">{open.ref}</span> <span title={open.message}>{open.message}</span>
      <span class="dim small">· {fmtDate(open.time)} · {short(open.hash)}</span>
    {:else}
      {t('panels.stashesTitle')}
    {/if}
  {/snippet}
  {#snippet actions()}
    {#if open}
      {@render stashButtons(open)}
      <button onclick={() => stashBranch(open)} title={t('panels.stashBranchTooltip')}>{t('panels.stashBranch')}</button>
    {:else}
      <button onclick={stashChanges}>{t('panels.stashChanges')}</button>
    {/if}
  {/snippet}
  {#if open}
    <div class="content">
      <div class="files" style="width:{filesPane.size}px">
        {#if contentError}
          <div class="empty err">{contentError}</div>
        {:else if !content}
          <div class="empty dim">{t('panels.stashLoading')}</div>
        {:else}
          <ChangedFiles files={content.files} selected={file?.path ?? null} onOpen={openFile} empty={t('panels.stashNoFiles')} />
          {#if content.untrackedOmitted}<div class="empty dim small">
              {t('panels.stashUntrackedOmitted', { count: content.untrackedOmitted })}
            </div>{/if}
        {/if}
      </div>
      <div class="splitter" use:splitter={filesPane.drag}></div>
      <div class="diff">
        {#if file}
          <DiffView {diff} mode="readonly" title={fileLabel(file)} path={file.path} canIgnoreSpace />
        {/if}
      </div>
    </div>
  {:else}
    <div class="body">
      {#if stashError}<div class="empty err">{stashError}</div>{/if}
      {#each stashes as s (s.ref)}
        <div class="srow row">
          <span class="mono dim">{s.ref}</span>
          <span class="grow ellipsis" title={s.message}>{s.message}</span>
          <span class="dim small">{fmtDate(s.time)}</span>
          <button onclick={() => (opened = { repo: repo()!, hash: s.hash })} title={t('panels.stashShowTooltip')}>
            {t('panels.stashShow')}
          </button>
          {@render stashButtons(s)}
        </div>
      {:else}
        {#if !stashError}<div class="empty">{t('panels.noStashes')}</div>{/if}
      {/each}
    </div>
  {/if}
</Panel>

<style>
  .back-btn {
    padding: 0 4px;
    margin-right: 4px;
  }
  .content {
    display: flex;
    flex: 1;
    min-height: 0;
    border-top: 1px solid var(--border);
  }
  .files {
    flex-shrink: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
  }
  .diff {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .empty {
    padding: 12px;
  }
</style>
