// The interactive rebase's plan: which commits combine, what message each resulting commit gets, and
// whether the plan can run. This is what gets written into history.
import type { RebaseAction, RebaseStep } from './api'

/** A row of the list: a commit, what to do with it, and its new message when reworded. */
export interface PlanRow {
  c: { hash: string; message: string }
  action: RebaseAction
  msg: string
}

/** A kept commit (`lead`) and the squash / fixup rows combined into it (row indexes). */
export interface Group {
  lead: number
  members: number[]
  /** a squash / fixup with no kept commit above it */
  bad: boolean
}

const combines = (a: RebaseAction) => a === 'squash' || a === 'fixup'

/** The commits the rebase makes, top to bottom; dropped rows are in none. */
export function planGroups(rows: readonly PlanRow[]): Group[] {
  const out: Group[] = []
  rows.forEach((r, i) => {
    if (r.action === 'drop') return
    if (combines(r.action) && out.length) out[out.length - 1].members.push(i)
    else out.push({ lead: i, members: [], bad: combines(r.action) })
  })
  return out
}

/** Each row's group, by row index. */
export function groupByRow(groups: readonly Group[]): Map<number, Group> {
  const m = new Map<number, Group>()
  for (const g of groups) for (const i of [g.lead, ...g.members]) m.set(i, g)
  return m
}

/** Squashes (not only fixups) go into the group's commit: its message combines theirs. */
export const hasSquash = (rows: readonly PlanRow[], g: Group) => g.members.some((i) => rows[i].action === 'squash')

/** Like the Squash dialog: the messages of the kept commit (reworded or not) and of each squashed one;
 * fixups are left out. */
export function defaultCombined(rows: readonly PlanRow[], g: Group): string {
  const lead = rows[g.lead]
  const squashed = g.members.filter((i) => rows[i].action === 'squash').map((i) => rows[i].c.message)
  return [lead.action === 'reword' ? lead.msg : lead.c.message, ...squashed].join('\n\n')
}

/**
 * The group's final message, or null when its kept commit keeps its own. `combined`: messages edited
 * by hand, by the hash of the group's kept commit.
 */
export function groupMessage(rows: readonly PlanRow[], g: Group, combined: Readonly<Record<string, string>>): string | null {
  const lead = rows[g.lead]
  if (hasSquash(rows, g)) return combined[lead.c.hash] ?? defaultCombined(rows, g)
  return lead.action === 'reword' ? lead.msg : null
}

/** Why the plan can't run: a squash / fixup with nothing above to combine into, every commit dropped, an empty message. */
export type PlanError =
  { kind: 'cantCombine'; hash: string; action: RebaseAction } | { kind: 'allDropped' } | { kind: 'emptyMessage'; hash: string }

export function planErrors(rows: readonly PlanRow[], groups: readonly Group[], combined: Readonly<Record<string, string>>): PlanError[] {
  const errors: PlanError[] = []
  for (const g of groups) if (g.bad) errors.push({ kind: 'cantCombine', hash: rows[g.lead].c.hash, action: rows[g.lead].action })
  if (!groups.length) errors.push({ kind: 'allDropped' })
  for (const g of groups) {
    const m = g.bad ? null : groupMessage(rows, g, combined)
    if (m !== null && !m.trim()) errors.push({ kind: 'emptyMessage', hash: rows[g.lead].c.hash })
  }
  return errors
}

/** The plan would leave the history as it is: the commits in their order, each picked or reworded to the same message. */
export function planUnchanged(rows: readonly PlanRow[], original: readonly { hash: string }[]): boolean {
  return rows.every(
    (r, i) => r.c.hash === original[i]?.hash && (r.action === 'pick' || (r.action === 'reword' && r.msg.trim() === r.c.message.trim())),
  )
}

/** The steps for the backend: each row's action, and on each group's kept commit its new message (null: its own). */
export function planSteps(rows: readonly PlanRow[], groups: readonly Group[], combined: Readonly<Record<string, string>>): RebaseStep[] {
  const byRow = groupByRow(groups)
  return rows.map((r, i) => {
    const g = byRow.get(i)
    return { hash: r.c.hash, action: r.action, message: g && g.lead === i && !g.bad ? groupMessage(rows, g, combined) : null }
  })
}
