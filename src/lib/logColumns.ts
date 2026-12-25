// The Log's columns: how wide the graph and the author, date and hash columns are, and how they share
// the panel with the subject. Text widths are measured by the Log (canvas); the geometry is here.

export type Col = 'author' | 'date' | 'hash'
export const COLS: Col[] = ['author', 'date', 'hash']
export const COL_MIN = 36
/** The widest the auto fit makes a column; a width dragged by hand goes up to COL_DRAG_MAX instead. */
export const COL_MAX: Record<Col, number> = { author: 320, date: 260, hash: 160 }
export const COL_DRAG_MAX = 600
/** before the font is known, or with nothing to measure */
export const COL_DEFAULT: Record<Col, number> = { author: 130, date: 140, hash: 70 }
/** room beside the measured text, so it doesn't touch the next column */
const COL_PAD = 6
/** the narrowest a column gets when the panel is too narrow for all of them (it ellipsizes) */
const COL_SQUEEZED_MIN = 24

/** The auto width of `col` for its widest content (`measured` px; 0: none measured). */
export function fitColumn(col: Col, measured: number): number {
  return measured ? Math.min(COL_MAX[col], Math.max(COL_MIN, measured + COL_PAD)) : COL_DEFAULT[col]
}

/** A column's width while its header edge is dragged `dx` px from where it was `start` px wide. The
 * handle sits on the column's left edge: dragging left widens it. */
export const dragWidth = (start: number, dx: number) => Math.round(Math.max(COL_MIN, Math.min(COL_DRAG_MAX, start - dx)))

// ───── the graph ─────
/** one lane of the graph (px) */
export const LANE = 14
/** room on each side of the lanes (px) */
const GRAPH_INSET = 4
/** The widest the graph column gets: a repository with hundreds of stale branches has hundreds of
 * lanes, and lanes past this aren't drawn. */
export const GRAPH_MAX_W = 260
/** how many rows from the top decide the graph's width: enough for the history in view, without
 * going through every row of a long history on each page loaded */
const GRAPH_SAMPLE_ROWS = 2000
/** a filtered Log draws no lanes, only each commit's dot */
const FILTERED_GRAPH_W = 18

/** The graph column's width for the laid-out `rows` (GraphRow.width: lanes used). */
export function graphWidth(rows: readonly { width: number }[], filtered: boolean): number {
  if (filtered) return FILTERED_GRAPH_W
  const lanes = Math.max(...rows.slice(0, GRAPH_SAMPLE_ROWS).map((g) => g.width), 1)
  return Math.min(lanes * LANE + 2 * GRAPH_INSET, GRAPH_MAX_W)
}

/** the middle of `lane` in the graph column */
export const laneX = (lane: number) => GRAPH_INSET + lane * LANE + LANE / 2

// ───── sharing the panel ─────
/** keep in sync with .subject min-width */
const SUBJ_MIN = 90
/** the part of the panel the subject keeps */
const SUBJ_SHARE = 0.25
/** in a panel narrower than this the hash is left out: the subjects need the room (the details show it) */
const HASH_MIN_PANEL = 520
/** the author gives way down to this before the date does: a date cut to "Jun 2…" says little */
const AUTHOR_MIN = 80
/** 5 flex gaps + right padding */
const ROW_CHROME = 5 * 6 + 8
/** the most of the room the graph may take, and the least it keeps */
const GRAPH_SHARE = 0.4
const GRAPH_MIN_SHOWN = 40

/**
 * Fit the graph and the columns into a panel `panelW` px wide (0: not measured yet) so nothing
 * overlaps: the subject keeps SUBJ_SHARE of it, the graph takes at most GRAPH_SHARE of the rest, and
 * when they don't fit what is left the author shrinks first, then the date with it (ellipsized). A cut
 * hash is no use: it keeps its width, but for what it was dragged wider than a hash, or is left out (0).
 */
export function fitLayout(panelW: number, graphW: number, want: Record<Col, number>): { graph: number; cols: Record<Col, number> } {
  if (!panelW) return { graph: graphW, cols: want }
  const room = Math.max(0, panelW - ROW_CHROME - Math.max(SUBJ_MIN, Math.round(panelW * SUBJ_SHARE)))
  const graph = Math.min(graphW, Math.max(GRAPH_MIN_SHOWN, Math.floor(room * GRAPH_SHARE)))
  const free = room - graph
  const hash = panelW < HASH_MIN_PANEL ? 0 : Math.min(want.hash, Math.max(COL_DEFAULT.hash, free - want.author - want.date))
  const budget = Math.max(0, free - hash)
  const author = Math.min(want.author, Math.max(AUTHOR_MIN, budget - want.date))
  const k = Math.min(1, budget / (author + want.date))
  const squeeze = (w: number) => Math.max(COL_SQUEEZED_MIN, Math.floor(w * k))
  return { graph, cols: { author: squeeze(author), date: squeeze(want.date), hash } }
}
