/** Shared by the views that show git blame (AnnotateView, DiffView's annotations). */
import type { BlameCommit } from './api'
import { formatLocale } from './i18n'

/** A commit's date in a blame column (numeric, in the user's locale). */
export const blameDate = (t: number) =>
  new Date(t * 1000).toLocaleDateString(formatLocale(), { year: 'numeric', month: '2-digit', day: '2-digit' })

/** Each commit's background: newer commits get a stronger tint, like JetBrains' annotation colours. */
export function blameShades(commits: BlameCommit[]): string[] {
  const times = [...new Set(commits.filter((c) => !c.uncommitted).map((c) => c.time))].sort((a, b) => a - b)
  const rank = new Map(times.map((t, i) => [t, i]))
  return commits.map((c) => {
    if (c.uncommitted) return 'var(--add-bg)'
    const k = times.length > 1 ? rank.get(c.time)! / (times.length - 1) : 1
    return `rgba(53, 116, 240, ${(0.03 + 0.27 * k).toFixed(3)})`
  })
}
