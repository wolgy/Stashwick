import type { Commit } from './api'

export interface Edge {
  from: number
  to: number
  color: number
}
export interface GraphRow {
  col: number
  color: number
  /** lane at top → node */
  incoming: { from: number; color: number }[]
  /** node → lane at bottom */
  outgoing: { to: number; color: number }[]
  /** lanes passing straight through */
  passes: Edge[]
  width: number
}

/** Lane state carried between pages, so appending a page only lays out the new rows. */
export interface GraphState {
  lanes: (string | null)[]
  colors: number[]
  nextColor: number
  /**
   * The next commit of the main line, which keeps the first lane: the base branch's tip, then
   * each one's first parent. While set, lane 0 is kept for it (other branches start at lane 1),
   * so main is the leftmost straight line on every page. Null: no lane is kept.
   */
  mainNext: string | null
}
/** `mainTip`: the commit the main line starts at (the base branch's tip), or null for none. */
export const newGraphState = (mainTip: string | null = null): GraphState => ({
  lanes: mainTip ? [null] : [],
  colors: mainTip ? [MAIN] : [],
  nextColor: 0,
  mainNext: mainTip,
})

/**
 * Lanes whose straight-through lines are kept per row. The graph column is at most a few hundred px
 * (14 px a lane), but a history with hundreds of open branches has that many lanes passing every
 * row: keeping them all cost hundreds of thousands of edges per page.
 */
export const MAX_PASS_LANES = 64

/**
 * Color index for commits (and the lines below them) that are already in a main branch: on a
 * protected one (a remote's main, master or default branch), or on a local main branch in a
 * repository without protected branches.
 */
export const MAIN = -1
/** Color index for commits on a local main branch only, not pushed to a protected branch yet. */
export const LOCAL_MAIN = -2

/** The color a commit has for being in a main branch (see MAIN, LOCAL_MAIN); null: not in one. */
export const mainColor = (c: Commit) => (c.mainUnpushed ? LOCAL_MAIN : c.inMain ? MAIN : null)

/**
 * Assign commits (each listed above its parents) to lanes, IDEA/gitk style.
 * `state` is updated in place: pass the same object for the next page to continue where it ended.
 */
export function layoutGraph(commits: Commit[], state: GraphState = newGraphState()): GraphRow[] {
  const { lanes, colors } = state
  const rows: GraphRow[] = []
  // lane 0 is kept for the main line while there is one
  const firstFree = () => {
    const from = state.mainNext ? 1 : 0
    const i = lanes.indexOf(null, from)
    return i === -1 ? Math.max(lanes.length, from) : i
  }

  for (const c of commits) {
    const main = mainColor(c)
    const top = lanes.slice()
    const topColors = colors.slice()
    const onMainLine = c.hash === state.mainNext
    let col = onMainLine ? 0 : lanes.indexOf(c.hash)
    if (onMainLine) {
      lanes[0] = c.hash
      // the main line continues with the first parent (none: it ends here, lane 0 is free again)
      state.mainNext = c.parents[0] ?? null
    } else if (col === -1) {
      col = firstFree()
      lanes[col] = c.hash
      colors[col] = main ?? state.nextColor++
    }
    // ancestors of a main commit are in main too, so the lines below it have its main color
    const color = main ?? colors[col]
    const incoming: GraphRow['incoming'] = []
    top.forEach((h, i) => {
      if (h === c.hash) incoming.push({ from: i, color: topColors[i] })
    })
    for (let i = 0; i < lanes.length; i++) if (lanes[i] === c.hash) lanes[i] = null

    const outgoing: GraphRow['outgoing'] = []
    c.parents.forEach((p, k) => {
      let idx = lanes.indexOf(p)
      if (p === state.mainNext && idx === -1) {
        // a parent on the main line: its lane is the first one
        idx = 0
        lanes[0] = p
        colors[0] = main ?? MAIN
      } else if (k === 0 && idx > col) {
        // keep the first-parent line straight; lanes converge at the parent
        lanes[col] = p
        colors[col] = color
        idx = col
      } else if (idx === -1) {
        if (k === 0) {
          idx = col
          colors[idx] = color
        } else {
          idx = firstFree()
          colors[idx] = main ?? state.nextColor++
        }
        lanes[idx] = p
      }
      outgoing.push({ to: idx, color: main ?? colors[idx] })
    })
    while (lanes.length > (state.mainNext ? 1 : 0) && lanes[lanes.length - 1] === null) {
      lanes.pop()
      colors.pop()
    }
    const passes: Edge[] = []
    for (let i = 0; i < Math.min(top.length, MAX_PASS_LANES); i++) {
      const h = top[i]
      if (h && h !== c.hash) passes.push({ from: i, to: i, color: topColors[i] })
    }
    rows.push({
      col,
      color,
      incoming,
      outgoing,
      passes,
      width: Math.max(top.length, lanes.length, col + 1),
    })
  }
  return rows
}

const LANE_COLORS = [
  '#4c9aff', '#f5a623', '#36b37e', '#e5556f', '#a77bf3', '#00b8d9', '#ff8b3d', '#8bc34a', '#f06292', '#ffd54f',
]
/** grey: settled; tan: on main, but only here (a tone none of the lanes has) */
const MAIN_COLOR = '#8a8f98'
const LOCAL_MAIN_COLOR = '#b08a5a'
export const laneColor = (i: number) => (i === MAIN ? MAIN_COLOR : i === LOCAL_MAIN ? LOCAL_MAIN_COLOR : LANE_COLORS[i % LANE_COLORS.length])
