/** a circle of radius `r` */
const ring = (x: number, y: number, r: number) => `M${x + r} ${y}a${r} ${r} 0 1 1-${2 * r} 0a${r} ${r} 0 1 1 ${2 * r} 0Z`
const dot = (x: number, y = 12) => ring(x, y, 1.2)

/**
 * Icons, drawn on one 24×24 grid with the same stroke so they look alike on every platform
 * (Unicode symbols such as ⟳ ⚙ ✕ ⋯ come from whatever fallback font the system picks, and each
 * fills its box differently). Every icon is a list of stroked paths; dots are tiny closed circles.
 */
export const icons = {
  // a clockwise circle arrow (r 9), with its arrowhead at the top right
  refresh: ['M21 12a9 9 0 1 1-2.64-6.36', 'M15.2 6.5h4v-4'],
  // the same arrow, counter-clockwise: undo / rollback
  rollback: ['M3 12a9 9 0 1 0 2.64-6.36', 'M8.8 6.5h-4v-4'],
  // an eight-tooth gear (outer r 10, root r 7.6) around a hub (r 3)
  settings: [
    'M19.16 9.47L21.8 10.01V13.99L19.16 14.53L18.86 15.27L20.33 17.53L17.53 20.33L15.27 18.86L14.53 19.16L13.99 21.8H10.01L9.47 19.16L8.73 18.86L6.47 20.33L3.67 17.53L5.14 15.27L4.84 14.53L2.2 13.99V10.01L4.84 9.47L5.14 8.73L3.67 6.47L6.47 3.67L8.73 5.14L9.47 4.84L10.01 2.2H13.99L14.53 4.84L15.27 5.14L17.53 3.67L20.33 6.47L18.86 8.73Z',
    ring(12, 12, 3),
  ],
  close: ['M6 6l12 12', 'M18 6L6 18'],
  plus: ['M12 5v14', 'M5 12h14'],
  minus: ['M5 12h14'],
  more: [dot(5), dot(12), dot(19)],
  previous: ['M15 5l-7 7 7 7'],
  next: ['M9 5l7 7-7 7'],
  down: ['M5 9l7 7 7-7'],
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
  eye: ['M2 12c2.5-4.7 6-7 10-7s7.5 2.3 10 7c-2.5 4.7-6 7-10 7s-7.5-2.3-10-7Z', ring(12, 12, 3)],
  // a folder with its tab at the left, closed; open: its front leans forward from the bottom edge
  folder: ['M3 17V7a2 2 0 0 1 2-2h4.2l2.4 2.5H19a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z'],
  folderOpen: [
    'M4.2 19A1.7 1.7 0 0 1 3 17.4V7a2 2 0 0 1 2-2h4.2l2.4 2.5H17a2 2 0 0 1 2 2V11',
    'M4.2 19L7 12.2A2 2 0 0 1 8.8 11H22l-2.7 6.8A2 2 0 0 1 17.4 19Z',
  ],
  // a branch leaving a line of commits
  branch: [ring(6, 5, 2.6), ring(6, 19, 2.6), ring(18, 7, 2.6), 'M6 7.6v8.8', 'M18 9.6c0 5-12 2-12 6.8'],
  // two overlapping squares: a worktree, a repository's checkout
  worktree: ['M3.5 3.5h12v12h-12Z', 'M8.5 8.5h12v12h-12Z'],
  // a padlock
  lock: ['M5 11h14v9.5H5Z', 'M8 11V7.5a4 4 0 0 1 8 0V11'],
  // a dashed arrow down; an arrow down onto, and up to, a bar
  fetch: ['M12 3v2.5', 'M12 9.5v2.5', 'M12 16v4', 'M6 14.5l6 6 6-6'],
  pull: ['M12 3v13', 'M6 10.5l6 6 6-6', 'M5 21h14'],
  push: ['M12 21V8', 'M6 13.5l6-6 6 6', 'M5 3h14'],
  // a tag outline, its hole at the top right and its point at the bottom left (as IntelliJ IDEA's)
  tag: ['M13 3h7a1 1 0 0 1 1 1v7l-9.5 9.5a1.5 1.5 0 0 1-2.1 0l-5.9-5.9a1.5 1.5 0 0 1 0-2.1Z', ring(16.5, 7.5, 1.5)],
  // a cloud: the remotes
  remote: ['M7 19a4.5 4.5 0 0 1-.6-8.96A6 6 0 0 1 17.9 9.6A4.75 4.75 0 0 1 17.3 19Z'],
  // an exclamation mark in a triangle
  warning: ['M12 3.5L2.5 20h19Z', 'M12 10v4.5', dot(12, 17.2)],
  flag: ['M6 21V4h12.5l-3 4.5 3 4.5H6'],
  // three quarters of a circle, to be turned
  spinner: ['M12 3a9 9 0 1 1-9 9'],
}
export type IconName = keyof typeof icons
