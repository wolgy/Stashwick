import type { Area } from '../types'

/**
 * Words used all over the app. Only add a key here when it means exactly the same in every place
 * that uses it (a button label, not a sentence); otherwise give the place its own key in its area.
 */
export default {
  ok: 'OK',
  cancel: 'Cancel',
  close: 'Close',
  save: 'Save',
  delete: 'Delete',
  remove: 'Remove',
  rename: 'Rename',
  apply: 'Apply',
  open: 'Open',
  create: 'Create',
  add: 'Add',
  browse: 'Browse…',
  refresh: 'Refresh',
  continue: 'Continue',
  skip: 'Skip',
  abort: 'Abort',
  loading: 'Loading…',
  today: 'Today {time}',
  yesterday: 'Yesterday {time}',
  workingTree: 'Working tree',
  /** what is in progress in a checkout: a badge in the sidebar, the State column of the overview */
  stateMerging: 'merging',
  stateRebasing: 'rebasing',
  stateCherryPicking: 'cherry-picking',
  stateReverting: 'reverting',
  files: { one: '{count} file', other: '{count} files' },
  commits: { one: '{count} commit', other: '{count} commits' },
} satisfies Area
