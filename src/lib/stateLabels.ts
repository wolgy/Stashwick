// What a checkout has in progress (StateKind), in the three places it is named.
import type { StateKind } from './bindings/StateKind'
import { t, type Key } from './i18n'

/** `badge`: a sidebar or Overview badge ("merging"); `banner`: the banner over the tabs ("Merge in
 * progress"); `reason`: one of the Overview's attention reasons ("merge in progress") */
export type StateForm = 'badge' | 'banner' | 'reason'

const LABELS: Record<Exclude<StateKind, ''>, Record<StateForm, Key>> = {
  merging: { badge: 'common.stateMerging', banner: 'app.mergeInProgress', reason: 'overview.mergeInProgress' },
  rebasing: { badge: 'common.stateRebasing', banner: 'app.rebaseInProgress', reason: 'overview.rebaseInProgress' },
  'cherry-picking': { badge: 'common.stateCherryPicking', banner: 'app.cherryPickInProgress', reason: 'overview.cherryPickInProgress' },
  reverting: { badge: 'common.stateReverting', banner: 'app.revertInProgress', reason: 'overview.revertInProgress' },
}

/** The state `kind` in words; a kind without a label (none, or one the backend added) as it is. */
export function stateText(kind: string, form: StateForm): string {
  const key = LABELS[kind as keyof typeof LABELS]?.[form]
  return key ? t(key) : kind
}
