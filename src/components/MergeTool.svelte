<script lang="ts">
  import Icon from './Icon.svelte'
  import { api, type ConflictVersions } from '../lib/api'
  import { app, repo, op, confirm, toast, openInEditor } from '../lib/store.svelte'
  import { t } from '../lib/i18n'
  import Rich from '../lib/i18n/Rich.svelte'
  import { merge3, buildResult, resolvedLines, type Chunk, type Resolution } from '../lib/diff3'
  import { acceptSide } from '../lib/actions'
  import { newest } from '../lib/newest'

  let v = $state<ConflictVersions | null>(null)
  let chunks = $state<Chunk[]>([])
  let error = $state<string | null>(null)
  let editing = $state<number | null>(null)
  let expanded = $state<Record<number, boolean>>({})

  /** only the latest file's versions are shown: Save would write them into the file open now */
  const versionsLoad = newest()
  $effect(() => {
    const f = app.mergeFile
    const r = repo()
    v = null
    chunks = []
    error = null
    editing = null
    expanded = {}
    if (!f || !r) {
      versionsLoad.cancel()
      return
    }
    versionsLoad.run(
      api.conflictVersions(r, f),
      (x) => {
        v = x
        if (x.ours !== null && x.theirs !== null && !x.binary) chunks = merge3(x.base ?? '', x.ours, x.theirs)
      },
      (e) => (error = String(e)),
    )
  })

  const conflicts = $derived(chunks.filter((c) => c.kind === 'conflict') as Extract<Chunk, { kind: 'conflict' }>[])
  const unresolved = $derived(conflicts.filter((c) => c.resolution === null).length)
  const autoCount = $derived(chunks.filter((c) => c.kind === 'auto').length)
  const deletedSide = $derived(v && !v.binary && (v.ours === null || v.theirs === null))

  function close() {
    app.mergeFile = null
  }
  /** Escape closes it like the other full-window views; while a chunk's text is being edited, it
   * ends the editing first. Nothing is written until Save. */
  function onWindowKey(e: KeyboardEvent) {
    if (!app.mergeFile || app.dialog || app.menu || e.key !== 'Escape') return
    e.preventDefault()
    if (editing !== null) editing = null
    else close()
  }

  function resolve(i: number, r: Resolution) {
    const c = chunks[i]
    if (c.kind !== 'conflict') return
    if (r === 'custom' && c.resolution !== 'custom') c.custom = resolvedLines(c).join('')
    c.resolution = r
    editing = r === 'custom' ? i : null
  }

  async function resolveAll(side: 'ours' | 'theirs') {
    for (const c of conflicts) c.resolution = side
  }

  async function save() {
    const f = app.mergeFile
    if (!f) return
    if (
      unresolved &&
      !(await confirm(t('merge.unresolvedTitle'), t('merge.unresolvedConfirm', { count: unresolved }), t('merge.saveAnyway'), true))
    )
      return
    if (app.mergeFile !== f) return
    const content = buildResult(chunks, v?.oursLabel, v?.theirsLabel)
    const res = await op(t('merge.resolveOp', { path: f }), (r) => api.resolveConflict(r, f, content))
    if (res !== undefined) {
      toast('success', t('merge.resolvedToast', { path: f }))
      nextOrClose()
    }
  }

  async function accept(side: 'ours' | 'theirs') {
    const f = app.mergeFile
    if (f && (await acceptSide(f, side))) nextOrClose()
  }

  function nextOrClose() {
    const next = app.status?.files.find((x) => x.conflict && x.path !== app.mergeFile)
    app.mergeFile = next ? next.path : null
  }

  const lines = (arr: string[]) => arr.map((l) => l.replace(/\r?\n$/, ''))
  const COLLAPSE = 8
</script>

<svelte:window onkeydown={onWindowKey} />

{#if app.mergeFile}
  <div class="back">
    <div class="tool">
      <div class="head row">
        <div class="grow">
          <div class="title"><Rich k="merge.title" p={{ path: app.mergeFile }} /></div>
          {#if app.status?.state.detail}<div class="dim small">{app.status.state.detail}</div>{/if}
        </div>
        {#if chunks.length}
          <span class="muted small">
            {t('merge.conflictsSummary', { count: conflicts.length, unresolved })} · {t('merge.autoMerged', { count: autoCount })}
          </span>
        {/if}
        <button class="flat" onclick={() => openInEditor([app.mergeFile!])} title={t('merge.openInEditorTip')}>
          {t('merge.openInEditor')}
        </button>
        <button class="flat" onclick={close} title={t('common.close')}><Icon name="close" /></button>
      </div>

      {#if error}
        <div class="empty">{error}</div>
      {:else if !v}
        <div class="empty">{t('common.loading')}</div>
      {:else if v.binary || deletedSide}
        <div class="empty">
          <div>
            {#if v.binary}
              <p>{t('merge.binaryChoose')}</p>
            {:else}
              <p>
                {v.ours === null
                  ? t('merge.deletedOursModifiedTheirs', { ours: v.oursLabel, theirs: v.theirsLabel })
                  : t('merge.modifiedOursDeletedTheirs', { ours: v.oursLabel, theirs: v.theirsLabel })}
              </p>
            {/if}
            <div class="row" style="justify-content:center;gap:10px">
              <button onclick={() => accept('ours')}>
                {v.ours === null ? t('merge.deleteFileSide', { label: v.oursLabel }) : t('merge.keepSide', { label: v.oursLabel })}
              </button>
              <button onclick={() => accept('theirs')}>
                {v.theirs === null ? t('merge.deleteFileSide', { label: v.theirsLabel }) : t('merge.keepSide', { label: v.theirsLabel })}
              </button>
            </div>
          </div>
        </div>
      {:else}
        <div class="cols row">
          <div class="col-h ours">{v.oursLabel}</div>
          <div class="col-h result">{t('merge.result')}</div>
          <div class="col-h theirs">{v.theirsLabel}</div>
        </div>
        <div class="grid mono">
          {#each chunks as c, i}
            {#if c.kind === 'same'}
              {@const ls = lines(c.lines)}
              {#if ls.length > COLLAPSE * 2 + 3 && !expanded[i]}
                <div class="chunk same">
                  <pre>{ls.slice(0, COLLAPSE).join('\n')}</pre>
                  <pre>{ls.slice(0, COLLAPSE).join('\n')}</pre>
                  <pre>{ls.slice(0, COLLAPSE).join('\n')}</pre>
                </div>
                <button class="fold" onclick={() => (expanded[i] = true)}>
                  ⋯ {t('merge.unchangedLines', { count: ls.length - COLLAPSE * 2 })} ⋯
                </button>
                <div class="chunk same">
                  <pre>{ls.slice(-COLLAPSE).join('\n')}</pre>
                  <pre>{ls.slice(-COLLAPSE).join('\n')}</pre>
                  <pre>{ls.slice(-COLLAPSE).join('\n')}</pre>
                </div>
              {:else}
                <div class="chunk same">
                  <pre>{ls.join('\n')}</pre>
                  <pre>{ls.join('\n')}</pre>
                  <pre>{ls.join('\n')}</pre>
                </div>
              {/if}
            {:else if c.kind === 'auto'}
              <div class="chunk auto">
                <pre class:changed={c.side !== 'theirs'}>{lines(c.side === 'theirs' ? c.base : c.lines).join('\n')}</pre>
                <pre class="res">{lines(c.lines).join('\n')}</pre>
                <pre class:changed={c.side !== 'ours'}>{lines(c.side === 'ours' ? c.base : c.lines).join('\n')}</pre>
              </div>
            {:else}
              <div class="chunk conflict" class:resolved={c.resolution !== null}>
                <div class="side">
                  <pre>{lines(c.ours).join('\n')}</pre>
                  <button class="take" onclick={() => resolve(i, 'ours')} title={t('merge.acceptThisSideTip')}>
                    {t('merge.accept')} »
                  </button>
                </div>
                <div class="mid">
                  {#if editing === i}
                    <textarea class="mono" rows={Math.max(3, c.custom.split('\n').length)} bind:value={c.custom}></textarea>
                  {:else if c.resolution === null}
                    <pre class="unres">{lines(resolvedLines(c, v.oursLabel, v.theirsLabel)).join('\n')}</pre>
                  {:else}
                    <pre class="res">{lines(resolvedLines(c)).join('\n') || ' '}</pre>
                  {/if}
                  <div class="opts row">
                    <button class="flat mini" class:on={c.resolution === 'ours'} onclick={() => resolve(i, 'ours')}>
                      {t('merge.left')}
                    </button>
                    <button class="flat mini" class:on={c.resolution === 'theirs'} onclick={() => resolve(i, 'theirs')}>
                      {t('merge.right')}
                    </button>
                    <button class="flat mini" class:on={c.resolution === 'ours+theirs'} onclick={() => resolve(i, 'ours+theirs')}>
                      {t('merge.leftRight')}
                    </button>
                    <button class="flat mini" class:on={c.resolution === 'theirs+ours'} onclick={() => resolve(i, 'theirs+ours')}>
                      {t('merge.rightLeft')}
                    </button>
                    <button
                      class="flat mini"
                      class:on={c.resolution === 'base'}
                      onclick={() => resolve(i, 'base')}
                      title={t('merge.baseTip')}
                    >
                      {t('merge.base')}
                    </button>
                    <button class="flat mini" class:on={c.resolution === 'custom'} onclick={() => resolve(i, 'custom')}>
                      {t('merge.edit')}
                    </button>
                    {#if c.resolution !== null}<button class="flat mini" onclick={() => resolve(i, null)}>{t('merge.reset')}</button>{/if}
                  </div>
                </div>
                <div class="side">
                  <pre>{lines(c.theirs).join('\n')}</pre>
                  <button class="take" onclick={() => resolve(i, 'theirs')} title={t('merge.acceptThisSideTip')}>
                    « {t('merge.accept')}
                  </button>
                </div>
              </div>
            {/if}
          {/each}
        </div>
        <div class="foot row">
          <button onclick={() => accept('ours')}>{t('merge.acceptLeftWhole')}</button>
          <button onclick={() => accept('theirs')}>{t('merge.acceptRightWhole')}</button>
          {#if conflicts.length > 1}
            <button class="flat" onclick={() => resolveAll('ours')}>{t('merge.allToLeft')}</button>
            <button class="flat" onclick={() => resolveAll('theirs')}>{t('merge.allToRight')}</button>
          {/if}
          <span class="row end">
            <button onclick={close}>{t('common.cancel')}</button>
            <button class="primary" onclick={save}>{t('merge.saveMarkResolved')}</button>
          </span>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .back {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    z-index: 65;
    display: flex;
    padding: 20px;
  }
  .tool {
    flex: 1;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border: 1px solid var(--border2);
    border-radius: 8px;
    overflow: hidden;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.5);
  }
  .head {
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    gap: 10px;
  }
  .title {
    overflow-wrap: anywhere;
    font-weight: 600;
  }
  .title :global(code) {
    font-family: var(--mono);
  }
  .small {
    font-size: 12px;
  }
  .cols {
    display: grid !important;
    grid-template-columns: 1fr 1fr 1fr;
    border-bottom: 1px solid var(--border);
  }
  .col-h {
    padding: 4px 10px;
    font-size: 12px;
    font-weight: 600;
  }
  .col-h.ours {
    color: var(--accent-text);
  }
  .col-h.theirs {
    color: var(--ok);
  }
  .col-h.result {
    text-align: center;
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
  }
  .grid {
    flex: 1;
    overflow: auto;
    background: var(--bg2);
    font-size: 12px;
    line-height: 18px;
  }
  .chunk {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
  }
  .chunk > *,
  .chunk pre {
    min-width: 0;
  }
  pre {
    margin: 0;
    padding: 0 10px;
    white-space: pre-wrap;
    word-break: break-all;
    tab-size: 4;
    user-select: text;
    -webkit-user-select: text;
  }
  .chunk > :nth-child(2) {
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
  }
  .same pre {
    color: var(--fg2);
  }
  .auto pre.changed,
  .auto pre.res {
    background: var(--add-bg);
  }
  .conflict {
    border-top: 1px solid var(--warn);
    border-bottom: 1px solid var(--warn);
    margin: 2px 0;
  }
  .conflict .side {
    background: var(--conf-bg);
    display: flex;
    flex-direction: column;
    position: relative;
  }
  .conflict .side pre {
    flex: 1;
    padding-top: 2px;
    padding-bottom: 2px;
  }
  .conflict.resolved .side {
    background: transparent;
    opacity: 0.75;
  }
  .take {
    align-self: flex-end;
    margin: 2px 6px 4px;
    font-family: var(--ui);
    font-size: 11px;
    padding: 0 8px;
  }
  .side:last-child .take {
    align-self: flex-start;
  }
  .mid {
    display: flex;
    flex-direction: column;
  }
  .mid pre {
    flex: 1;
    padding-top: 2px;
  }
  .unres {
    background: var(--conf-bg);
    color: var(--fg2);
  }
  .res {
    background: var(--add-bg);
  }
  .mid textarea {
    margin: 4px;
    font-size: 12px;
    line-height: 18px;
    resize: vertical;
    font-family: var(--mono);
  }
  .opts {
    flex-wrap: wrap;
    gap: 2px;
    padding: 2px 4px 4px;
    font-family: var(--ui);
  }
  .mini {
    font-size: 11px;
    padding: 0 6px;
  }
  .mini.on {
    background: var(--sel);
  }
  .fold {
    width: 100%;
    border: none;
    border-radius: 0;
    background: var(--panel);
    color: var(--fg3);
    font-size: 11px;
    padding: 1px;
  }
  .foot .end {
    margin-left: auto;
  }
  .foot {
    flex-wrap: wrap;
    flex: none;
    padding: 8px 12px;
    border-top: 1px solid var(--border);
    gap: 8px;
  }
</style>
