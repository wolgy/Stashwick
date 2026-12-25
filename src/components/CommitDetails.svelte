<script lang="ts">
  import { untrack } from 'svelte'
  import { api, type ChangedFile, type CommitDetail, type ContainingBranches, type IssueLinks, type RefLabel } from '../lib/api'
  import { app, repo, showMenu, toast } from '../lib/store.svelte'
  import { trackerLink } from '../lib/repoConfig'
  import { splitter, copyText, fmtDate, short } from '../lib/ui'
  import { resizable } from '../lib/resizable.svelte'
  import { t } from '../lib/i18n'
  import { linkify } from '../lib/links'
  import type { RefKind } from '../lib/bindings/RefKind'
  import RefIcons from './RefIcons.svelte'
  import ChangedFiles from './ChangedFiles.svelte'

  // The Log's details panel: the selected commit's changed files, message (with links), author,
  // dates, branches and tags, the branches that contain it, and its parents.
  let {
    detail,
    refs,
    active,
    below,
    maxHeight,
    openPath,
    onSelect,
    onOpenFile,
    onFileMenu,
    onLabelCheckout,
    onLabelMenu,
  }: {
    detail: CommitDetail | null
    /** the commit's branches and tags (the row can show only those that fit) */
    refs: RefLabel[]
    /** false while the Log is hidden: what is asked again when refs move waits until it is shown */
    active: boolean
    /** they lie under the list, not beside it */
    below: boolean
    /** how high they may be there */
    maxHeight: number
    /** the file whose diff is open */
    openPath: string | null
    /** select another commit (a parent) */
    onSelect: (hash: string) => void
    onOpenFile: (f: ChangedFile) => void
    onFileMenu: (f: ChangedFile, e: MouseEvent) => void
    /** a branch or tag label double-clicked, on the commit `hash` */
    onLabelCheckout: (r: RefLabel, hash: string) => void
    onLabelMenu: (refs: RefLabel[], e: MouseEvent) => void
  } = $props()

  // the splitter is on the details panel's left edge, or its top one when it lies under the list
  const width = resizable('log.details', 330, 240, 800, { invert: true })
  const height = resizable('log.detailsHeight', 240, 120, () => maxHeight, { axis: 'y', invert: true })
  let fileList = $state<ChangedFiles>()
  /** The previous (-1) or next (1) changed file, as ↑ / ↓ in the list. */
  export function step(d: number) {
    fileList?.step(d)
  }

  /** where #123 / !123 link to in this repository (its remote's site); read once per repository */
  let issueLinks = $state.raw<{ repo: string; links: IssueLinks } | null>(null)
  $effect(() => {
    const r = repo()
    if (!r || issueLinks?.repo === r) return
    api.issueLinks(r).then(
      (links) => {
        if (repo() === r) issueLinks = { repo: r, links }
      },
      () => {},
    )
  })
  /** the message, with its web addresses, issue numbers and tracker references as links */
  const messageParts = $derived(
    detail ? linkify(detail.message, issueLinks?.repo === repo() ? issueLinks.links : null, trackerLink(repo())) : [],
  )
  const openLink = (url: string) => api.openUrl(url).catch((err) => toast('error', String(err)))
  /** A message link opens in the browser on a left or middle click, never in the app's own window. */
  function linkClick(e: MouseEvent, url: string) {
    e.preventDefault()
    if (e.button <= 1) openLink(url)
  }
  function linkMenu(url: string, e: MouseEvent) {
    showMenu(e, [
      { label: t('log.openLink'), action: () => openLink(url) },
      { label: t('log.copyLink'), action: () => copyText(url) },
    ])
  }

  /** the branches whose history includes the commit (b null: still looking, or it failed) */
  let contains = $state.raw<{ hash: string; b: ContainingBranches | null; failed?: boolean } | null>(null)
  /** the last query's repo, commit and refs; a reply to an older one is dropped */
  let containsKey = ''
  /** branches listed by name; the rest are in the "+N more" tooltip */
  const CONTAINS_SHOWN = 20
  const containsAll = $derived<{ n: string; kind: RefKind }[]>(
    contains?.b
      ? [...contains.b.local.map((n) => ({ n, kind: 'local' as const })), ...contains.b.remote.map((n) => ({ n, kind: 'remote' as const }))]
      : [],
  )
  // asked apart from the details (it can take a while without a commit-graph file), and again when
  // refs move; while the Log is hidden, not until it is shown again
  const detailHash = $derived(detail?.hash)
  $effect(() => {
    const h = detailHash
    const r = repo()
    const key = `${r}\0${h}\0${app.refsToken}`
    if (!h || !r) {
      contains = null
      containsKey = ''
      return
    }
    if (!active || key === containsKey) return
    containsKey = key
    if (untrack(() => contains)?.hash !== h) contains = { hash: h, b: null }
    api.containingBranches(r, h).then(
      (b) => {
        if (containsKey === key) contains = { hash: h, b }
      },
      () => {
        if (containsKey === key) contains = { hash: h, b: null, failed: true }
      },
    )
  })

  const refKind = (k: RefKind) =>
    t(({ head: 'log.refHead', local: 'log.refLocal', remote: 'log.refRemote', tag: 'log.refTag' } as const)[k])
</script>

<div class="splitter" class:h={below} use:splitter={below ? height.drag : width.drag}></div>

<div class="details" class:below style={below ? `height:${height.size}px` : `width:${width.size}px`}>
  {#if detail}
    <ChangedFiles bind:this={fileList} files={detail.files} selected={openPath} onOpen={onOpenFile} onMenu={onFileMenu} />
    <div class="meta selectable">
      <div class="msg">
        {#each messageParts as part}{#if part.url}<a
              href={part.url}
              title={part.url}
              draggable="false"
              onclick={(e) => linkClick(e, part.url!)}
              onauxclick={(e) => linkClick(e, part.url!)}
              oncontextmenu={(e) => linkMenu(part.url!, e)}
            >
              {part.text}
            </a>{:else}{part.text}{/if}{/each}
      </div>
      <div class="kv">
        <span class="dim">{t('log.commit')}</span>
        <span class="mono">
          {detail.hash.slice(0, 12)} <button class="flat tiny" onclick={() => copyText(detail!.hash)}>{t('log.copyHash')}</button>
        </span>
        <span class="dim">{t('log.author')}</span><span>{detail.author} &lt;{detail.email}&gt;</span>
        <span class="dim">{t('log.date')}</span><span>{fmtDate(detail.authorTime)}</span>
        {#if detail.committer !== detail.author || detail.commitTime !== detail.authorTime}
          <span class="dim">{t('log.committer')}</span><span>
            {detail.committer} &lt;{detail.committerEmail}&gt;, {fmtDate(detail.commitTime)}
          </span>
        {/if}
        {#if refs.length}
          <span class="dim">{t('log.refs')}</span>
          <span class="detail-refs">
            {#each refs as r}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <span
                class="rlabel"
                class:current={r.current}
                ondblclick={() => onLabelCheckout(r, detail!.hash)}
                oncontextmenu={(e) => onLabelMenu([r], e)}
              >
                <RefIcons refs={[r]} />{r.name}
              </span>
            {/each}
          </span>
        {/if}
        <span class="dim" title={t('log.inBranchesTip')}>{t('log.inBranches')}</span>
        <span class="detail-refs">
          {#if contains?.failed}
            <span class="dim">{t('log.inBranchesFailed')}</span>
          {:else if !contains?.b}
            <span class="dim">{t('log.inBranchesLoading')}</span>
          {:else if !containsAll.length}
            <span class="dim">{t('log.inBranchesNone')}</span>
          {:else}
            {#each containsAll.slice(0, CONTAINS_SHOWN) as b (b.kind + b.n)}<span class="ref {b.kind}" title={refKind(b.kind)}>
                {b.n}
              </span>{/each}
            {#if containsAll.length > CONTAINS_SHOWN}
              <span
                class="dim"
                title={containsAll
                  .slice(CONTAINS_SHOWN)
                  .map((b) => b.n)
                  .join('\n')}
              >
                {t('log.inBranchesMore', { count: containsAll.length - CONTAINS_SHOWN })}
              </span>
            {/if}
          {/if}
        </span>
        {#if detail.parents.length}
          <span class="dim">{t('log.parents')}</span>
          <span class="detail-refs">
            {#each detail.parents as p}<button class="flat tiny mono" onclick={() => onSelect(p)}>{short(p)}</button>{/each}
          </span>
        {/if}
      </div>
    </div>
  {:else}
    <div class="empty">{t('log.selectCommit')}</div>
  {/if}
</div>

<style>
  /* a branch or tag: its tag icon(s) and name, as in the Log's rows */
  .rlabel {
    display: inline-flex;
    align-items: center;
    margin-right: 10px;
    white-space: nowrap;
    color: var(--fg2);
    --ref-icon: 15px;
  }
  .details {
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    min-width: 0;
  }
  .meta {
    border-top: 1px solid var(--border);
    padding: 10px 12px;
    max-height: 50%;
    overflow-y: auto;
    flex: none;
  }
  /* under the list: the files on the left, the message on the right */
  .details.below {
    flex-direction: row;
  }
  .below > :global(.changed) {
    flex: 1 1 42%;
    min-width: 0;
  }
  .below .meta {
    flex: 1 1 58%;
    min-width: 0;
    max-height: none;
    border-top: none;
    border-left: 1px solid var(--border);
  }
  .msg {
    white-space: pre-wrap;
    margin-bottom: 10px;
    word-break: break-word;
  }
  .msg a {
    color: var(--accent);
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
  }
  .kv {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    overflow-wrap: anywhere;
    gap: 3px 10px;
    font-size: 12px;
  }
  .detail-refs {
    display: flex;
    flex-wrap: wrap;
    gap: 3px 0;
  }
  .detail-refs .ref {
    max-width: 100%;
    white-space: normal;
  }
  .detail-refs .rlabel {
    max-width: 100%;
    white-space: normal;
    overflow-wrap: anywhere;
    color: var(--fg);
  }
  .tiny {
    padding: 0 4px;
    font-size: 11px;
  }
</style>
