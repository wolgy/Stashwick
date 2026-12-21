// The texts a Fetch All / Pull All run reports with (see report in syncActions.ts).
import type { BulkResult } from './api'
import { t, type Key } from './i18n'

type Outcome = BulkResult['outcome']

const OUTCOME_TITLES: Record<Outcome, Key> = {
  fetched: 'actions.bulkRepoFetched',
  updated: 'actions.bulkRepoUpdated',
  'up-to-date': 'actions.bulkRepoUpToDate',
  skipped: 'actions.bulkRepoSkipped',
  error: 'actions.bulkRepoFailed',
}
const OUTCOME_COUNTS: Record<Outcome, Key> = {
  fetched: 'actions.bulkCountFetched',
  updated: 'actions.bulkCountUpdated',
  'up-to-date': 'actions.bulkCountUpToDate',
  skipped: 'actions.bulkCountSkipped',
  error: 'actions.bulkCountFailed',
}
/** the order of the counts in the result toast */
const COUNT_ORDER: Outcome[] = ['updated', 'fetched', 'up-to-date', 'skipped', 'error']

/** Console title of one repository's result in a run titled `title`. */
export const outcomeTitle = (o: Outcome, p: { title: string; repo: string }) => t(OUTCOME_TITLES[o], p)

/** A result with nothing to read (up to date, or fetched without output): these share one Console entry. */
export const isQuiet = (r: BulkResult) => r.outcome === 'up-to-date' || (r.outcome === 'fetched' && !r.message)

/**
 * The run's toast: how many repositories had each outcome ("2 updated · 1 failed"), an error when
 * one failed. `cancelled`: the user stopped the run.
 */
export function bulkToast(title: string, res: BulkResult[], cancelled: boolean): { kind: 'info' | 'error' | 'success'; text: string } {
  const counts = new Map<Outcome, number>()
  for (const r of res) counts.set(r.outcome, (counts.get(r.outcome) ?? 0) + 1)
  const summary = COUNT_ORDER.flatMap((o) => (counts.has(o) ? [t(OUTCOME_COUNTS[o], { count: counts.get(o)! })] : [])).join(' · ')
  if (cancelled) return { kind: 'info', text: t('actions.bulkCancelled', { title, summary }) }
  const failed = counts.has('error')
  let text: string
  if (!summary) text = t('actions.bulkNothing', { title })
  else if (failed || counts.has('skipped')) text = t('actions.bulkSummaryDetails', { title, summary })
  else text = t('actions.bulkSummary', { title, summary })
  return { kind: failed ? 'error' : 'success', text }
}
