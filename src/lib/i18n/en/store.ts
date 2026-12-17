import type { Area } from '../types'

/** src/lib/store.svelte.ts and src/lib/ui.ts: app state, op() wrapper, config, refresh. */
export default {
  /** {error}: why reading the settings file failed */
  loadConfigFailed: 'Could not load config: {error}',
  /** toast after copying to the clipboard; {name}: the text copied (a branch name, a path…) */
  copied: 'Copied {name}',
  copyFailed: 'Could not copy {name}',
  /** tooltips of a toast's Copy button (before / just after copying) and its failure toast */
  copyToast: 'Copy the message',
  toastCopied: 'Copied',
  copyToastFailed: 'Could not copy the message',
  /** Console entry title; {repo}: a repository's folder name */
  notWatching: 'Not watching {repo} for changes; checking it every few seconds instead',
  /** error toast of an operation; {title}: the operation (e.g. "Push main"), {error}: git's message */
  opFailed: '{title} failed:\n{error}',
  /** {workspace}: the workspace's name */
  reposAdded: { one: 'Added {count} repository to {workspace}', other: 'Added {count} repositories to {workspace}' },
  openRepoFailed: 'Could not open the repository',
  /** {repo}: a repository's folder name, {workspace}: the workspace's name */
  repoAdded: 'Added {repo} to {workspace}',
} satisfies Area
