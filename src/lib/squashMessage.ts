/**
 * The message offered for a squash (Merge → squash, Finish Worktree → squash) of commits with
 * `subjects`, oldest first: the only subject, or the oldest as the title with every subject listed;
 * `branch` when there are none.
 */
export function squashMessage(branch: string, subjects: string[]) {
  if (subjects.length <= 1) return subjects[0] ?? branch
  return `${subjects[0]}\n\n${subjects.map((x) => `* ${x}`).join('\n')}`
}
