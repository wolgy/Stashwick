/**
 * The oldest git Stashwick works with: `git worktree list --porcelain -z` (the sidebar's and the
 * Worktrees view's list) came in git 2.36. Older git fails it with a usage message.
 */
export const MIN_GIT = '2.36'

/** The version number in `git --version`'s output ("git version 2.34.1" → "2.34.1"); null if none. */
export function gitVersionNumber(text: string): string | null {
  return /\bversion (\d+\.\d+(?:\.\d+)?)/.exec(text)?.[1] ?? null
}

/** Whether `git --version`'s output names a git older than MIN_GIT (false when it names none). */
export function gitTooOld(text: string): boolean {
  const v = gitVersionNumber(text)
  if (!v) return false
  const [major, minor] = v.split('.').map(Number)
  const [minMajor, minMinor] = MIN_GIT.split('.').map(Number)
  return major < minMajor || (major === minMajor && minor < minMinor)
}
