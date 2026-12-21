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
  /** Sign-in dialog for git or ssh (fetch, push, clone); its detail shows git's own prompt, in English */
  signInTitle: 'Sign In',
  signInMessage: 'Git needs an answer to go on:',
  /** field label for a password, token or passphrase */
  signInSecret: 'Password, token or passphrase',
  signInText: 'Answer',
  signIn: 'Sign In',
  /** ssh connects to a host for the first time; the detail shows its fingerprint */
  signInHostTitle: 'Unknown Host',
  signInHostMessage:
    'This is the first connection to this host. Check its fingerprint before you connect: once accepted, it is added to your known hosts.',
  signInConnect: 'Connect',
  /** {version}: the git in use (e.g. 2.34.1), {min}: the oldest that works (2.36) */
  gitTooOld:
    'Stashwick needs Git {min} or later, and the Git in use is {version}: worktrees aren’t listed. Install a newer Git, or choose one in Settings → Git executable.',
  /** {workspace}: the workspace's name */
  reposAdded: { one: 'Added {count} repository to {workspace}', other: 'Added {count} repositories to {workspace}' },
  openRepoFailed: 'Could not open the repository',
  /** {repo}: a repository's folder name, {workspace}: the workspace's name */
  repoAdded: 'Added {repo} to {workspace}',
} satisfies Area
