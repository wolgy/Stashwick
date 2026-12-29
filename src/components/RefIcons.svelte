<script lang="ts" module>
  import type { RefKind } from '../lib/api'
  import { icons } from '../lib/icons'

  /** the colour of each kind of ref (the same as the `.ref` labels in app.css); the current branch is HEAD's */
  const COLOR: Record<RefKind | 'current', string> = {
    head: 'var(--ref-current)',
    current: 'var(--ref-current)',
    local: 'var(--ref-local)',
    remote: 'var(--ref-remote)',
    tag: 'var(--ref-tag)',
  }
  const [TAG, HOLE] = icons.tag
  /** how far (grid units) each tag of a stack sits from the next; most tags a stack draws */
  const STEP = 7
  const MOST = 5
  let next = 0
</script>

<script lang="ts">
  /**
   * A tag icon per ref, stacked from left to right with the first ref in front (rightmost), coloured by
   * kind: one label of the Log standing for several refs (a branch and its upstream, compact labels)
   * shows how many and which kinds without a "+2".
   */
  let { refs }: { refs: { kind: RefKind; current?: boolean }[] } = $props()
  const id = `ref-tags-${next++}`
  /** back to front: the first ref is drawn last, on top */
  const shown = $derived(refs.slice(0, MOST).reverse())
  const width = $derived(24 + (shown.length - 1) * STEP)
</script>

<svg class="ref-icons" viewBox="0 0 {width} 24" style="width:calc(var(--ref-icon, 13px) * {width / 24})" aria-hidden="true">
  <!-- each tag hides what lies under the tag in front of it -->
  <defs>
    <mask {id} maskUnits="userSpaceOnUse" x="-2" y="-2" width={width + 4} height="28">
      <rect x="-2" y="-2" width={width + 4} height="28" fill="#fff" />
      <path d={TAG} transform="translate({STEP} 0)" fill="#000" stroke="#000" stroke-width="5" stroke-linejoin="round" />
    </mask>
  </defs>
  {#each shown as r, i}
    <g
      transform="translate({i * STEP} 0)"
      style:stroke={COLOR[r.current ? 'current' : r.kind]}
      mask={i < shown.length - 1 ? `url(#${id})` : undefined}
    >
      <path d={TAG} />
      <path d={HOLE} />
    </g>
  {/each}
</svg>

<style>
  .ref-icons {
    flex: none;
    height: var(--ref-icon, 13px);
    margin-right: 5px;
    vertical-align: -2px;
    fill: none;
    stroke-width: 1.7;
    stroke-linejoin: round;
  }
</style>
