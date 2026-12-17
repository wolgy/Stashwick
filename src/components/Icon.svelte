<script lang="ts" module>
  /**
   * Icons, drawn on one 24×24 grid with the same stroke so they look alike on every platform
   * (Unicode symbols such as ⟳ ⚙ ✕ ⋯ come from whatever fallback font the system picks, and each
   * fills its box differently). Every icon is a list of stroked paths; dots are tiny closed circles.
   */
  const dot = (x: number) => `M${x + 1.2} 12a1.2 1.2 0 1 1-2.4 0a1.2 1.2 0 1 1 2.4 0Z`
  const paths = {
    // a clockwise circle arrow (r 9), with its arrowhead at the top right
    refresh: ['M21 12a9 9 0 1 1-2.64-6.36', 'M15.2 6.5h4v-4'],
    // the same arrow, counter-clockwise: undo / rollback
    rollback: ['M3 12a9 9 0 1 0 2.64-6.36', 'M8.8 6.5h-4v-4'],
    // an eight-tooth gear (outer r 10, root r 7.6) around a hub (r 3)
    settings: [
      'M19.16 9.47L21.8 10.01V13.99L19.16 14.53L18.86 15.27L20.33 17.53L17.53 20.33L15.27 18.86L14.53 19.16L13.99 21.8H10.01L9.47 19.16L8.73 18.86L6.47 20.33L3.67 17.53L5.14 15.27L4.84 14.53L2.2 13.99V10.01L4.84 9.47L5.14 8.73L3.67 6.47L6.47 3.67L8.73 5.14L9.47 4.84L10.01 2.2H13.99L14.53 4.84L15.27 5.14L17.53 3.67L20.33 6.47L18.86 8.73Z',
      'M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z',
    ],
    close: ['M6 6l12 12', 'M18 6L6 18'],
    plus: ['M12 5v14', 'M5 12h14'],
    minus: ['M5 12h14'],
    more: [dot(5), dot(12), dot(19)],
    previous: ['M15 5l-7 7 7 7'],
    next: ['M9 5l7 7-7 7'],
    // two opposite arrows
    swap: ['M4 8h15', 'M15 4l4 4-4 4', 'M20 16H5', 'M9 12l-4 4 4 4'],
    // a pencil
    edit: ['M4 20h4L19 9l-4-4L4 16Z', 'M13 7l4 4'],
    // two overlapping sheets: copy
    copy: ['M9 9h11v11H9Z', 'M5 15H4V4h11v1'],
    // a tick: done
    check: ['M5 12.5l4.5 4.5L19 7'],
    // a bin with a lid
    trash: ['M4 7h16', 'M9 7V4h6v3', 'M6 7l1 13h10l1-13', 'M10 11v5', 'M14 11v5'],
    // a window with a left panel: hide / show the sidebar
    sidebar: ['M3 5h18v14H3Z', 'M9 5v14'],
    // an eye (an almond around a pupil, r 3): shown in the Log
    eye: ['M2 12c2.5-4.7 6-7 10-7s7.5 2.3 10 7c-2.5 4.7-6 7-10 7s-7.5-2.3-10-7Z', 'M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z'],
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
    /* the box; the drawing fills about 5/6 of it. Small buttons set --icon-size in their own CSS. */
    width: var(--icon-size, 18px);
    height: var(--icon-size, 18px);
    display: inline-block;
    vertical-align: middle;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
