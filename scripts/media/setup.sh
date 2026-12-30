#!/bin/sh
# The repositories the README's pictures show: a clone of git/git with two linked worktrees and two
# smaller repositories beside it.
# - git-doc-push: a documentation branch, four commits ahead (one a fix to the first, to squash
#   into it) and still editing: for Review, interactive rebase and the sidebar's change counts.
# - git-fsmonitor-tests: stopped in a merge with a conflict, for the merge tool and the Overview.
# Everything happens in $MEDIA_DIR (default /tmp/stashwick-media); nothing here pushes. Delete the
# worktree folders (git worktree remove --force) to make them again.
set -eu
dir=${MEDIA_DIR:-/tmp/stashwick-media}
repo=$dir/git
mkdir -p "$dir"
[ -d "$repo/.git" ] || git clone -q https://github.com/git/git "$repo"
cd "$repo"
# a clone of a public repository: make pushing impossible all the same
git remote set-url --push origin /nonexistent/no-push

# commit everything as one of the example authors
commit() { git -c user.name="$1" -c user.email="$2" commit -q -a -m "$3"; }
ada() { commit 'Ada Example' ada@example.com "$1"; }
# replace text in a file: edit FILE OLD NEW (literal strings, may span lines)
edit() { python3 -c 'import sys; p,a,b=sys.argv[1:]; s=open(p).read(); assert a in s, a; open(p,"w").write(s.replace(a,b,1))' "$@"; }

wt=$dir/git-doc-push
if [ ! -d "$wt" ]; then
  git worktree add -q --track -b doc/push-refspec-examples "$wt" origin/master
  cd "$wt"
  printf '\nTo push every branch under topic/ to the same names on teh remote:\n\n------------\n$ git push origin "refs/heads/topic/*:refs/heads/topic/*"\n------------\n' >> Documentation/git-push.adoc
  ada 'doc: push: show a refspec with a wildcard in the examples'
  edit Documentation/config/push.adoc 'and `current`. It is useful' 'and `current`. This is useful'
  ada 'doc: config: tighten the push.autoSetupRemote description'
  edit Documentation/git-push.adoc 'Push the current branch to the remote ref matching `master` in the' 'Push the current branch to the remote branch named `master` in the'
  ada 'doc: push: say "branch" where the example means a branch'
  edit Documentation/git-push.adoc 'names on teh remote' 'names on the remote'
  ada 'fixup! doc: push: show a refspec with a wildcard in the examples'
  # still editing: an example not committed yet
  printf '\nThe same with a negative refspec, to leave topic/wip out:\n\n------------\n$ git push origin "refs/heads/topic/*:refs/heads/topic/*" "^refs/heads/topic/wip"\n------------\n' >> Documentation/git-push.adoc
  edit Documentation/config/push.adoc 'If set to `true` assume' 'If set to `true`, assume'
  cd "$repo"
fi

wt=$dir/git-fsmonitor-tests
if [ ! -d "$wt" ]; then
  f=Documentation/git-fsmonitor--daemon.adoc
  old='This daemon communicates directly with commands like `git status`
using the link:technical/api-simple-ipc.html[simple IPC] interface
instead of the slower linkgit:githooks[5] interface.'
  # the other side of the merge: the same paragraph reworded differently, and one more line
  git branch -q -f fsmonitor/doc-wording origin/master
  git worktree add -q "$dir/tmp-wording" fsmonitor/doc-wording
  cd "$dir/tmp-wording"
  edit $f "$old" 'Commands like `git status` ask this daemon for changes over the
link:technical/api-simple-ipc.html[simple IPC] interface rather than
the slower linkgit:githooks[5] interface.'
  edit $f 'Runs a daemon in the foreground.' 'Runs the daemon in the foreground.'
  commit 'Cy Example' cy@example.com 'doc: fsmonitor--daemon: say who asks whom'
  cd "$repo"
  git worktree remove "$dir/tmp-wording"
  # this side, then the merge, which stops on the paragraph
  git worktree add -q --track -b fsmonitor/more-tests "$wt" origin/master
  cd "$wt"
  edit $f "$old" 'This daemon talks to commands like `git status` over the
link:technical/api-simple-ipc.html[simple IPC] interface, which is
faster than the linkgit:githooks[5] interface.'
  edit $f 'Starts a daemon in the background.' 'Starts the daemon in the background.'
  commit 'Bo Example' bo@example.com 'doc: fsmonitor--daemon: shorter IPC paragraph'
  git -c user.name='Bo Example' -c user.email=bo@example.com merge -q fsmonitor/doc-wording >/dev/null 2>&1 || true
  cd "$repo"
fi

git worktree list

# two more repositories of the workspace, smaller (blobs fetched as needed)
for r in git/git-scm.com gitgitgadget/gitgitgadget; do
  d=$dir/${r#*/}
  [ -d "$d/.git" ] || git clone -q --filter=blob:none "https://github.com/$r" "$d"
  git -C "$d" remote set-url --push origin /nonexistent/no-push
done
