// The two sides of a diff as files to annotate (DiffView's Annotate button runs git blame on each).
import { INDEX_REV, type ChangedFile, type FileStatus } from './api'

/** a file at a revision; rev null = the working tree, INDEX_REV = the index */
export type BlameSide = { repo: string; path: string; rev: string | null }
/** null: the diff has no such side (an added file has no old one) */
export type BlameSides = { old: BlameSide | null; new: BlameSide | null }

/** A file a commit changed: its first parent's version (by its old name when renamed) beside the commit's. */
export function commitFileSides(repo: string, f: ChangedFile, hash: string, parents: string[]): BlameSides {
  return {
    old: f.status === 'A' || !parents.length ? null : { repo, path: f.origPath ?? f.path, rev: parents[0] },
    new: f.status === 'D' ? null : { repo, path: f.path, rev: hash },
  }
}

/** A tracked file in the Commit tab: staged, HEAD's version beside the index's; else the index's beside the working tree's. */
export function workingFileSides(repo: string, f: FileStatus, staged: boolean): BlameSides {
  if (staged)
    return {
      old: f.index === 'A' ? null : { repo, path: f.origPath ?? f.path, rev: 'HEAD' },
      new: f.index === 'D' ? null : { repo, path: f.path, rev: INDEX_REV },
    }
  return { old: { repo, path: f.path, rev: INDEX_REV }, new: f.worktree === 'D' ? null : { repo, path: f.path, rev: null } }
}
