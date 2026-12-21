// ⌘K / Ctrl+K asks for the commit message box. The Commit tab may not be shown yet (another tab
// was), so the request waits here until CommitView takes it.
let wanted = $state(false)

export function requestCommitBoxFocus() {
  wanted = true
}
export const commitBoxFocusWanted = () => wanted
export function commitBoxFocusTaken() {
  wanted = false
}
