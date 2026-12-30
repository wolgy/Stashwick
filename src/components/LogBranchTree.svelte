<script lang="ts">
  import Icon from './Icon.svelte'
  import Caret from './Caret.svelte'
  import FolderLabel from './FolderLabel.svelte'
  import type { BranchInfo } from '../lib/api'
  import { app, repo, showMenu, setCopySource, type MenuItem } from '../lib/store.svelte'
  import { checkout, otherWorktree } from '../lib/actions'
  import { branchMenuItems, tagMenuItems } from '../lib/menus'
  import { chosenBase } from '../lib/repoConfig'
  import { splitter, splitRemote } from '../lib/ui'
  import { resizable } from '../lib/resizable.svelte'
  import { toggleRef, existingRefs, soleRef } from '../lib/branchSet'
  import { clickSelection, clickKind, type Selection } from '../lib/selection'
  import { folderRows, type FolderRow } from '../lib/branchFolders'
  import { t } from '../lib/i18n'

  // The Log's branch tree: All branches and HEAD, then the local branches, each remote's branches and
  // the tags, filtered by name. It sets the branches the Log shows (see branchSet.ts) and jumps to a
  // branch's head, both through the Log.
  let {
    onSetBranches,
    onJump,
  }: {
    /** show these revisions in the Log (see branchSet.ts; none: all branches) */
    onSetBranches: (refs: string[]) => void
    /** jump to the branch's head in the Log */
    onJump: (b: BranchInfo) => void
  } = $props()

  /** how much further in a folder's branches start (px) */
  const DIR_INDENT = 14
  const tree = resizable('log.tree', 220, 140, 500, { leave: 330 })

  let treeFilter = $state('')
  let collapsed = $state<Record<string, boolean>>({ tags: true })
  /** the branches and tags selected in the tree (row highlight; the eyes show the set instead) */
  let treeSel = $state<Selection>({ keys: [], anchor: null })
  const treeSelSet = $derived(new Set(treeSel.keys))
  /** the branch or tag (full name) last clicked in the tree: a click may jump instead of filtering, and ⌘C copies it */
  let picked: string | null = null

  /** The Log's branch filter was set: ⌘C no longer copies the branch clicked last. */
  export function forgetPick() {
    picked = null
  }
  // another repository: none of its branches is selected
  $effect(() => {
    app.config.activeRepo
    picked = null
    treeSel = { keys: [], anchor: null }
  })

  const shownSet = $derived(new Set(app.logFilter.branches))

  // a remote with hundreds of branches starts folded (until opened, or a filter narrows it)
  const remoteFolded = (name: string, n: number) => collapsed['r:' + name] ?? n > 200

  const tf = $derived(treeFilter.toLowerCase())
  const locals = $derived(app.branches.filter((b) => b.kind === 'local' && b.name.toLowerCase().includes(tf)))
  const remotesByName = $derived.by(() => {
    const m: Record<string, BranchInfo[]> = {}
    for (const b of app.branches) {
      if (b.kind !== 'remote' || !b.name.toLowerCase().includes(tf)) continue
      const r = splitRemote(b).remote
      m[r] ??= []
      m[r].push(b)
    }
    return m
  })
  const tags = $derived(app.branches.filter((b) => b.kind === 'tag' && b.name.toLowerCase().includes(tf)))

  // branches in folders by the `/` in their names. A folder starts closed, unless it holds the current
  // branch; a branch filter opens them all.
  const currentName = $derived(app.branches.find((b) => b.kind === 'local' && b.current)?.name ?? '')
  const dirKey = (section: string, path: string) => `d:${section}:${path}`
  const dirOpen = (section: string, path: string, holdsCurrent: boolean) => !!tf || !(collapsed[dirKey(section, path)] ?? !holdsCurrent)
  // (rows are built only for the sections and remotes that are open: a folded remote can hold thousands)
  const localRows = $derived(
    collapsed.local
      ? []
      : folderRows(
          locals,
          (b) => b.name,
          (p) => dirOpen('l', p, currentName.startsWith(p + '/')),
        ),
  )
  const remoteRows = $derived(
    Object.fromEntries(
      Object.entries(remotesByName).map(([r, list]) => [
        r,
        collapsed.remote || remoteFolded(r, list.length)
          ? []
          : folderRows(
              list,
              (b) => b.name.slice(r.length + 1),
              (p) => dirOpen('r:' + r, p, false),
            ),
      ]),
    ),
  )
  const leaves = (rows: FolderRow<BranchInfo>[]) => rows.flatMap((x) => (x.kind === 'leaf' ? [x.item] : []))

  // the branches and tags the tree shows, top to bottom (Shift-click selects a range of them)
  const treeOrder = $derived(
    [
      ...(collapsed.local ? [] : leaves(localRows)),
      ...(collapsed.remote
        ? []
        : Object.entries(remotesByName).flatMap(([r, list]) => (remoteFolded(r, list.length) ? [] : leaves(remoteRows[r])))),
      ...(collapsed.tags ? [] : tags),
    ].map((b) => b.full),
  )

  /** a local branch's tooltip: its full name when a folder shows only the rest of it, what it tracks,
   * and the other worktree it is checked out in */
  function localBranchTip(b: BranchInfo, inFolder: boolean) {
    const lines = [b.upstream ? t('log.tracks', { upstream: b.upstream }) : t('log.noUpstream')]
    if (inFolder) lines.unshift(b.name)
    if (otherWorktree(b)) lines.push(t('log.checkedOutInWorktreeLine', { worktree: b.worktree ?? '' }))
    return lines.join('\n')
  }

  /** a single click on a branch or tag selects it and does as set in Settings (double-click checks out
   * either way); ⌘/Ctrl-click and Shift-click only select, for "Show in Log Only" */
  function clickTree(b: BranchInfo, e: MouseEvent) {
    const how = clickKind(e)
    treeSel = clickSelection(treeSel, b.full, treeOrder, how)
    if (how === 'plain') {
      const mode = app.config.settings.treeClick
      if (mode === 'filter') onSetBranches([b.full])
      else if (mode === 'jump') onJump(b)
    }
    picked = b.full
  }
  /** ⌘C after clicking in the branch tree copies the branch or tag clicked, else the one filtered on
   * (HEAD: the current branch); not a commit hash that Show in Log filtered on */
  function treeCopyName() {
    const f = picked ?? soleRef(app.logFilter.branches)
    return f === 'HEAD' ? app.status?.branch : app.branches.find((b) => b.full === f)?.name
  }
  /** right-click on a branch of a multi-selection: "Show in Log Only" for all of them; on another
   * branch: it alone is selected, with its full menu */
  function treeMenu(b: BranchInfo, e: MouseEvent) {
    if (treeSel.keys.length > 1 && treeSelSet.has(b.full)) {
      // without the ones deleted since they were selected
      const refs = existingRefs(treeSel.keys, app.branches)
      return showMenu(e, [{ label: t('log.showInLogOnly'), action: () => onSetBranches(refs) }])
    }
    treeSel = { keys: [b.full], anchor: b.full }
    const log: MenuItem[] = [
      { label: t('log.jumpToBranchHead'), action: () => onJump(b) },
      { label: t('log.showInLogOnly'), action: () => onSetBranches([b.full]) },
    ]
    showMenu(e, b.kind === 'tag' ? tagMenuItems(b, log) : branchMenuItems(b, ['-', ...log]))
  }
</script>

<!-- next to the base branch (BranchInfo.base): chosen with Use as Base Branch…, or found automatically
     (also while the chosen one is gone) -->
{#snippet baseMark(b: BranchInfo)}
  <span class="base-mark" title={t(chosenBase(repo()) === b.name ? 'log.baseTipChosen' : 'log.baseTip')}>{t('log.baseMark')}</span>
{/snippet}

<div class="tree" style="width:{tree.size}px">
  <div class="tree-search"><input type="text" placeholder={t('log.filterBranches')} bind:value={treeFilter} spellcheck="false" /></div>
  <div class="tree-body" role="presentation" onpointerdown={(e) => setCopySource(treeCopyName, e)}>
    <!-- filter choices, not selectable: their highlight is the filter. HEAD (current) replaces the set of
         branches, and stays highlighted while eyes add branches to it -->
    <button class="node top" class:on={!app.logFilter.branches.length} onclick={() => onSetBranches([])}>{t('log.allBranches')}</button>
    <button class="node top" class:on={shownSet.has('HEAD')} onclick={() => onSetBranches(['HEAD'])}>{t('log.headCurrent')}</button>

    <!-- a branch's eye adds it to the set of branches the Log shows, or takes it out; shown on hover, and always on the branches in the set -->
    <!-- a folder of branches (`fix/…`); `base`: the padding of the section's branches -->
    {#snippet dir(row: Extract<FolderRow<BranchInfo>, { kind: 'dir' }>, section: string, base: number)}
      <button
        class="node leaf dir"
        style:padding-left="{base - 12 + row.depth * DIR_INDENT}px"
        onclick={() => (collapsed[dirKey(section, row.key)] = row.open)}
        title={row.key}
      >
        <FolderLabel open={row.open} name={row.name} />
        <span class="dim">{row.count}</span>
      </button>
    {/snippet}
    {#snippet eye(b: BranchInfo)}
      {@const shown = shownSet.has(b.full)}
      <button
        class="flat eye"
        class:shown
        aria-pressed={shown}
        onclick={() => onSetBranches(toggleRef(app.logFilter.branches, b.full))}
        title={t(shown ? 'log.eyeHide' : 'log.eyeShow')}
      >
        <Icon name="eye" />
      </button>
    {/snippet}

    <button class="node head" onclick={() => (collapsed.local = !collapsed.local)}>
      <Caret open={!collapsed.local} />
      {t('log.local')} <span class="dim">{locals.length}</span>
    </button>
    {#if !collapsed.local}
      {#each localRows as row (row.key)}
        {#if row.kind === 'dir'}
          {@render dir(row, 'l', 22)}
        {:else}
          {@const b = row.item}
          <div class="leafrow">
            <button
              class="node leaf"
              style:padding-left="{22 + row.depth * DIR_INDENT}px"
              class:on={treeSelSet.has(b.full)}
              class:current={b.current}
              onclick={(e) => clickTree(b, e)}
              ondblclick={() => !b.current && checkout(b)}
              oncontextmenu={(e) => treeMenu(b, e)}
              title={localBranchTip(b, row.depth > 0)}
            >
              <span class="ellipsis grow">{b.current ? '◆ ' : ''}{row.name}</span>
              {#if b.base}{@render baseMark(b)}{/if}
              {#if otherWorktree(b)}<span class="wt" title={t('log.checkedOutInWorktree', { worktree: b.worktree ?? '' })}>
                  <Icon name="worktree" inline />
                </span>{/if}
              {#if b.ahead}<span class="ab">↑{b.ahead}</span>{/if}
              {#if b.behind}<span class="ab">↓{b.behind}</span>{/if}
              {#if b.gone}<span class="dim small">{t('log.gone')}</span>{/if}
            </button>
            {@render eye(b)}
          </div>
        {/if}
      {/each}
    {/if}

    <button class="node head" onclick={() => (collapsed.remote = !collapsed.remote)}>
      <Caret open={!collapsed.remote} />
      {t('log.remote')}
    </button>
    {#if !collapsed.remote}
      {#each Object.entries(remotesByName) as [rname, list] (rname)}
        {@const folded = remoteFolded(rname, list.length)}
        <button class="node sub" onclick={() => (collapsed['r:' + rname] = !folded)}>
          <Caret open={!folded} />
          {rname} <span class="dim">{list.length}</span>
        </button>
        {#if !folded}
          {#each remoteRows[rname] as row (row.key)}
            {#if row.kind === 'dir'}
              {@render dir(row, 'r:' + rname, 34)}
            {:else}
              {@const b = row.item}
              <div class="leafrow">
                <button
                  class="node leaf"
                  style:padding-left="{34 + row.depth * DIR_INDENT}px"
                  title={row.depth ? b.name : undefined}
                  class:on={treeSelSet.has(b.full)}
                  onclick={(e) => clickTree(b, e)}
                  ondblclick={() => checkout(b)}
                  oncontextmenu={(e) => treeMenu(b, e)}
                >
                  <span class="ellipsis">{row.name}</span>
                  {#if b.base}{@render baseMark(b)}{/if}
                </button>
                {@render eye(b)}
              </div>
            {/if}
          {/each}
        {/if}
      {/each}
    {/if}

    <button class="node head" onclick={() => (collapsed.tags = !collapsed.tags)}>
      <Caret open={!collapsed.tags} />
      {t('log.tags')} <span class="dim">{tags.length}</span>
    </button>
    {#if !collapsed.tags}
      {#each tags as b (b.full)}
        <div class="leafrow">
          <button
            class="node leaf"
            class:on={treeSelSet.has(b.full)}
            onclick={(e) => clickTree(b, e)}
            oncontextmenu={(e) => treeMenu(b, e)}
          >
            <span class="ellipsis">{b.name}</span>
          </button>
          {@render eye(b)}
        </div>
      {/each}
    {/if}
  </div>
</div>
<div class="splitter" use:splitter={tree.drag}></div>

<style>
  .wt {
    color: var(--accent-text);
    font-size: 11px;
  }
  .tree {
    flex: none;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    min-width: 0;
  }
  .tree-search {
    padding: 6px;
  }
  .tree-search input {
    width: 100%;
  }
  .tree-body {
    flex: 1;
    overflow-y: auto;
    padding: 0 4px 8px;
  }
  .node {
    display: flex;
    align-items: center;
    gap: 4px;
    width: 100%;
    text-align: left;
    background: none;
    border: none;
    border-radius: 4px;
    padding: 2px 6px;
    height: 22px;
  }
  .node:hover {
    background: var(--hover);
  }
  .node.on {
    background: var(--sel);
  }
  .node.head {
    font-weight: 600;
    margin-top: 6px;
    font-size: 12px;
  }
  .node.top {
    color: var(--fg2);
  }
  .node.sub {
    padding-left: 16px;
    font-size: 12.5px;
  }
  .node.leaf {
    padding-left: 22px;
    font-size: 12.5px;
  }
  /* a branch row: the branch, and its eye over the right end */
  .leafrow {
    position: relative;
  }
  .leafrow .node {
    padding-right: 24px;
  }
  .eye {
    position: absolute;
    right: 2px;
    top: 2px;
    height: 18px;
    width: 20px;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fg3);
    /* not visibility: a hidden button can't take the keyboard focus that shows it */
    opacity: 0;
    --icon-size: 14px;
  }
  .leafrow:hover .eye,
  .eye:focus-visible,
  .eye.shown {
    opacity: 1;
  }
  .eye.shown {
    color: var(--accent-text);
  }
  .node.current {
    color: var(--warn);
    font-weight: 600;
  }
  .ab {
    font-size: 11px;
    color: var(--accent-text);
  }
  .base-mark {
    flex: none;
    font-size: 10.5px;
    line-height: 1.3;
    color: var(--ok);
    border: 1px solid var(--ok);
    opacity: 0.85;
    border-radius: 3px;
    padding: 0 4px;
    margin-left: 6px;
  }
  .small {
    font-size: 11px;
  }
</style>
