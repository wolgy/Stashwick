// How much a repository or worktree needs a look: the Overview's dot and reasons, and the count on a
// folded sidebar section's header.
import type { RepoSummary } from './bindings/RepoSummary'
import type { BulkResult } from './bindings/BulkResult'
import { t } from './i18n'
import { stateText } from './stateLabels'

/** 0 nothing, 1 uncommitted changes, 2 behind, 3 diverged / last fetch failed, 4 conflicts / an
 * operation in progress / an error */
export type AttentionLevel = 0 | 1 | 2 | 3 | 4

/** Behind its upstream or worse: what a folded section's header counts and the Overview's header sums up. */
export const NEEDS_ATTENTION: AttentionLevel = 2

/** The level of what needs a look in summary `s`, with the last Fetch All / Pull All `note`, and
 * the reasons, most urgent first. */
export function attentionOf(s: RepoSummary | undefined, note: BulkResult | undefined): { level: AttentionLevel; reasons: string[] } {
  const found: [AttentionLevel, string][] = []
  if (s?.error) found.push([4, s.error])
  if (s?.conflicts) found.push([4, t('overview.conflictedFiles', { count: s.conflicts })])
  if (s?.state) found.push([4, stateText(s.state, 'reason')])
  if (note?.outcome === 'error') found.push([3, t('overview.lastFetchFailed', { error: note.message.split('\n')[0] })])
  if (s?.ahead && s.behind) {
    const reason = s.upstream
      ? t('overview.divergedFrom', { upstream: s.upstream, ahead: s.ahead, behind: s.behind })
      : t('overview.divergedFromUpstream', { ahead: s.ahead, behind: s.behind })
    found.push([3, reason])
  } else if (s?.behind) {
    const reason = s.upstream
      ? t('overview.behindBranch', { count: s.behind, upstream: s.upstream })
      : t('overview.behindUpstream', { count: s.behind })
    found.push([2, reason])
  }
  const uncommitted = (s?.changes ?? 0) - (s?.conflicts ?? 0)
  if (uncommitted > 0) found.push([1, t('overview.uncommittedChanges', { count: uncommitted })])
  return {
    level: found.reduce<AttentionLevel>((m, [l]) => (l > m ? l : m), 0),
    reasons: found.map(([, r]) => r),
  }
}
