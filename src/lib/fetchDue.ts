/** A repository's last fetch: when (ms), and how many auto fetches in a row have failed up to it. */
export interface LastFetch {
  at: number
  failures: number
}

/**
 * Whether auto fetch should fetch a repository now: `minutes` after its last fetch, or when it wasn't
 * fetched yet. After a second failure in a row the wait doubles with each one, up to 32 times: a
 * remote that needs a sign-in, or a VPN that is off, isn't asked over and over.
 */
export function fetchDue(last: LastFetch | undefined, minutes: number, now: number): boolean {
  if (!last) return true
  const wait = Math.max(1, minutes) * 60_000 * 2 ** Math.min(Math.max(last.failures - 1, 0), 5)
  return now - last.at >= wait
}
