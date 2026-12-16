<script lang="ts" module>
  /**
   * Toolbar icons, drawn on one 24×24 grid with the same stroke so they look the same size on every
   * platform (Unicode symbols such as ⟳ and ⚙ come from whatever fallback font the system picks, and
   * each fills its box differently). Both shapes reach about 2–22 on the grid.
   */
  const paths = {
    // a clockwise circle arrow (r 9), with its arrowhead at the top right
    refresh: ['M21 12a9 9 0 1 1-2.64-6.36', 'M15.2 6.5h4v-4'],
    // an eight-tooth gear (outer r 10, root r 7.6) around a hub (r 3)
    settings: [
      'M19.16 9.47L21.8 10.01V13.99L19.16 14.53L18.86 15.27L20.33 17.53L17.53 20.33L15.27 18.86L14.53 19.16L13.99 21.8H10.01L9.47 19.16L8.73 18.86L6.47 20.33L3.67 17.53L5.14 15.27L4.84 14.53L2.2 13.99V10.01L4.84 9.47L5.14 8.73L3.67 6.47L6.47 3.67L8.73 5.14L9.47 4.84L10.01 2.2H13.99L14.53 4.84L15.27 5.14L17.53 3.67L20.33 6.47L18.86 8.73Z',
      'M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z',
    ],
  }
  export type IconName = keyof typeof paths
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props()
</script>

<svg class="icon-svg" viewBox="0 0 24 24" aria-hidden="true">
  {#each paths[name] as d}<path {d} />{/each}
</svg>

<style>
  .icon-svg {
    display: block;
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
