<script lang="ts">
  import { icons, type IconName } from '../lib/icons'

  /** `inline`: beside text, as large as the text needs it, so it also works in a line cut off with an ellipsis */
  let { name, inline = false }: { name: IconName; inline?: boolean } = $props()
</script>

<svg class="icon-svg" class:inline viewBox="0 0 24 24" aria-hidden="true">
  {#each icons[name] as d}<path {d} />{/each}
</svg>

<style>
  .icon-svg {
    /* the box; the drawing fills about 5/6 of it. Small buttons set --icon-size in their own CSS. */
    width: var(--icon-size, 18px);
    height: var(--icon-size, 18px);
    display: inline-block;
    flex: none;
    vertical-align: middle;
    fill: none;
    stroke: currentColor;
    stroke-width: var(--icon-stroke, 1.8);
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .icon-svg.inline {
    width: 1.2em;
    height: 1.2em;
    vertical-align: -0.23em;
  }
</style>
