//! The commands that a coordinator is refused, and those that go through. The real shell and git have no part in it: these are only
//! read.

use super::{allowed, found, in_folder, of, refused, with, Found};

#[test]
fn shell_commands_that_write_are_refused() {
    refused(&[
        "echo x > a.txt",
        "echo x >>a.txt",
        "make &> log",
        "echo x 2>/dev/null >| a",
        "cat > \"src/a b.ts\" <<EOF\nhi\nEOF",
        "echo x | tee a",
        "echo x | sudo tee -a /etc/hosts",
        "if true; then echo x > a; fi",
        "for f in a b; do echo x > $f; done",
        "(cd src && echo x > a)",
        "cd /tmp; cd /work/app; echo x > a",
        "x=$(echo a > b)",
        r#"echo "$(echo a > b)""#,
        "echo `rm a`",
        "D=/work/app/src; echo x > $D/a",
        r#"D=~/notes && echo x > "$D/a""#,
        "echo x > a; ls; ls",
        "ls && { echo x; } > a",
        "if (( n > 3 )); then echo x > a; fi",
        "if (echo x > a); then ls; fi",
        "while (( n > 3 )) && rm a; do ls; done",
    ]);
}

#[test]
fn edits_in_place_are_refused() {
    refused(&[
        "sed -i '' 's/a/b/' a.ts",
        "sed -i s/a/b/ a.ts",
        "sed -Ei.bak s/a/b/ a.ts",
        "sed -i -e 's/a/b/' /work/x",
        "sed --in-place s/a/b/ a",
        "for f in $(git ls-files); do sed -i s/a/b/ $f; done",
        "git ls-files | xargs sed -i s/a/b/",
        "perl -pi -e s/a/b/ a.ts",
        r"find . -name x -exec sed -i s/a/b/ {} \;",
        "find src -name x -delete",
        "gawk -i inplace 1 a",
    ]);
}

#[test]
fn files_moved_and_removed_are_refused() {
    refused(&[
        "rm a",
        "rm -rf src",
        "mv a b",
        "mv a /tmp/",
        "mv /tmp/a .",
        "cp /tmp/a src/a",
        "cp -t src /tmp/a",
        "ln -s /tmp/a b",
        "touch a",
        "dd if=/tmp/a of=b",
        "patch -p1 < /tmp/a.diff",
        "env A=1 rm a",
        "timeout 5 rm a",
        r"\rm a",
        "/bin/rm a",
        r#"bash -c "rm a""#,
        r#"bash -lc "cd src; rm a""#,
        r#"eval "rm a""#,
        "bash <<EOF\nrm a\nEOF",
        "xargs rm a",
    ]);
}

#[test]
fn commits_and_pushes_are_refused() {
    refused(&[
        "git commit -m x",
        "git -C /work/other commit -am x",
        "cd ~/notes && git add -A && git commit -qF - <<E\ntext\nE",
        "git -c user.name=x commit",
        "GIT_EDITOR=true git commit --amend",
        "git push",
        "git push -u origin feat/x 2>&1 | tail -1",
        "git push origin main",
        "cd /tmp/clone && git push",
        "git push --tags origin main",
        "git push origin v1.0.0 main",
        "git push origin tag v1.0.0 main",
        "git push origin tag",
        "git cherry-pick abc",
        "git revert abc",
        "git apply /tmp/a.diff",
        "git am /tmp/a",
        "git rm a",
        "git mv a b",
        r#"cd "$(git rev-parse --show-toplevel)" && git commit -m x"#,
    ]);
}

#[test]
fn scripts_that_write_are_refused() {
    refused(&[
        "python3 - <<'E'\np='a.md'; s=open(p).read()\nopen(p,'w').write(s.replace('a','b'))\nE",
        r#"python3 -c "open('a.md', 'w').write('x')""#,
        "python3 - <<'E'\nfrom pathlib import Path\nPath('a.md').write_text('x')\nE",
        "python3 - a.md <<'E'\nimport sys\nopen(sys.argv[1],'w').write('x')\nE",
        "python3 - <<'E'\np='/work/a'; t=open('/tmp/in').read(); open(p,'w').write(t)\nE",
        r#"node -e "require('fs').writeFileSync('a.md','x')""#,
        r#"ruby -e 'File.write("a.md",1)'"#,
        r#"python3 -c "import sys; open(sys.argv[1],'w').write('x')" a.md"#,
        r#"python3 -c "import sys; open(sys.argv[1],'w').write('x')""#,
        "uv run python - <<'E'\nopen('a','a').write('x')\nE",
    ]);
    allowed(&[
        r#"python3 -c 'import json,sys; print(json.load(sys.stdin)["a"].replace("a","b"))'"#,
        "python3 - <<'E'\nprint(open('a.md').read())\nE",
        "python3 - <<'E'\np='/tmp/brief.md'; s=open(p).read(); open(p,'w').write(s.replace('a','b/c'))\nE",
        "python3 - /tmp/a <<'E'\nimport sys\ns=open(sys.argv[1]).read(); open(sys.argv[1],'w').write(s+'a/b')\nE",
        r#"python3 -c "import sys; open(sys.argv[1],'w').write('x')" /tmp/a"#,
        r#"node -e "require('fs').writeFileSync(process.argv[1],'x')" /tmp/a"#,
        r#"node -e "console.log(require('fs').readFileSync('a.md','utf8'))""#,
        "python3 /tmp/report.py",
        "perl -ne 'print if /open > x/' a",
    ]);
}

/// All that the role and the skills have a coordinator run.
#[test]
fn its_scripts_go_through() {
    allowed(&[
        "~/.claude/skills/heel-settings/settings.sh show",
        "~/.claude/skills/heel-settings/settings.sh --shared set Review thorough",
        "~/.claude/skills/heel-settings/settings.sh next add 'After merge: rm -rf old > new; git commit'",
        "~/.claude/skills/heel-settings/settings.sh next remove 2",
        "~/.claude/skills/heel-cleanup/sweep.sh",
        "~/.claude/skills/heel-cleanup/sweep.sh --remove w4D w4E",
        "~/.claude/skills/heel-cleanup/sweep-loop.sh",
        "~/.claude/skills/heel-kickoff/start-lead.sh fix/x --base feat/y --setup 'npm ci && cp ../.env .env' --model opus",
        "~/.claude/skills/heel-watch/wait-agent.sh fix-x --next",
        "~/.claude/skills/heel-watch/listen.sh main",
        "~/.claude/skills/heel-watch/tell-agent.sh fix-x - </tmp/brief.md",
        "~/.claude/skills/heel-watch/quiet.sh",
        "~/.claude/skills/heel-watch/may-merge.sh fix/x 3f2a1c9",
        "~/.claude/skills/heel-review/review.sh check fix/x",
        "~/.claude/skills/heel-review/review.sh diff fix/x",
        "~/.claude/skills/heel-review/review.sh done 1-2 ok",
        "~/.claude/skills/heel-watch/watch-ci.sh main",
        "~/.claude/skills/heel-watch/answer.sh fix-x 'yes; rm it > there'",
        "~/.claude/skills/heel-watch/tell-agent.sh fix-x 'and rm it > there; then go on'",
        "heel report --chat",
        "heel usage --chat",
        "heel layout",
        "heel update",
        "heel resume",
        "heel sidebar --write",
    ]);
}

#[test]
fn its_merges_and_its_herdr_and_git_commands_go_through() {
    allowed(&[
        "gh pr checks 42",
        "gh pr edit 42 --base main",
        "gh pr view 42 --json title | jq -r .title",
        "gh run rerun 81 --failed",
        "gh run list --branch fix/x",
        "gh stack link --base main 1 2",
        r#"gh api repos/o/r/actions/jobs/1/logs >"${TMPDIR:-/tmp}/ci.log""#,
        r#"grep -nEi 'error|fail' "${TMPDIR:-/tmp}/ci.log" | tail -n 20"#,
        r#"gh release create v1.0.0 --notes "a > b""#,
        "git fetch -q origin",
        "git fetch -q && git merge --ff-only origin/main",
        "git config branch.fix/x.coordReview you",
        "git config --unset branch.fix/x.coordHold",
        "~/.claude/skills/heel-watch/topic.sh fix/x review 'I want to read it > rm it'",
        "git -C ~/code/app pull --ff-only && ./install.sh",
        "git log --oneline origin/main..HEAD 2>/dev/null",
        "git show origin/main:a.md > /tmp/a.md",
        "git diff a...b 2>&1 | head",
        "git push origin --delete fix/x",
        "git push origin :fix/x",
        "git tag v0.2.0 origin/main && git push origin v0.2.0",
        "git push origin tag v1.2.3",
        "git push origin tag v1.2.3 v1.2.4",
        "git push origin app-v1.0.0-rc.8",
        "git push --tags",
        "git push origin --tags",
        "git worktree list",
        "git branch -d fix/x",
        "git commit --dry-run",
        r#"git log --grep "git commit""#,
        "herdr agent list",
        "herdr agent read fix-x --source recent-unwrapped --lines 40",
        r#"herdr agent prompt fix-x "$(cat /tmp/brief.md)""#,
        r#"herdr workspace create --cwd "$PWD" --label desk-work --no-focus"#,
        "herdr agent start desk-work --kind claude --pane p1 -- --permission-mode auto",
    ]);
}

#[test]
fn a_brief_is_text_and_not_a_command() {
    allowed(&[
        "herdr agent prompt fix-x \"$(cat <<'EOF'\nFrom the coordinator: don't `rm -rf src`, and it's (still) \"open\":\n  sed -i s/a/b/ a.ts > b; git commit -m x && git push\n$(rm a) ) } ' \" python: open('a','w')\nEOF\n)\"",
        "B=$(mktemp -t brief)\ncat > \"$B\" <<'EOF'\nFrom the coordinator: don't `rm -rf src`, and it's (still) \"open\":\n  sed -i s/a/b/ a.ts > b; git commit -m x && git push\n$(rm a) ) } ' \" python: open('a','w')\nEOF\nherdr agent prompt fix-x \"$(cat \"$B\")\"",
        "cat > /tmp/brief.md <<-'E'\n\tit's here > there\n\tE\necho sent",
        "echo 'rm a > b; git commit'",
        r#"echo "a > b" # > c"#,
        r#"herdr agent prompt fix-x "Move it: mv a b""#,
    ]);
    // And what comes after it is a command again.
    refused(&[
        "herdr agent prompt fix-x \"$(cat <<'EOF'\nFrom the coordinator: don't `rm -rf src`, and it's (still) \"open\":\n  sed -i s/a/b/ a.ts > b; git commit -m x && git push\n$(rm a) ) } ' \" python: open('a','w')\nEOF\n)\"; rm a",
    ]);
}

#[test]
fn shell_syntax_that_only_looks_like_a_write() {
    allowed(&[
        "[[ $a > $b && $c < d ]] && echo yes",
        "(( a > 3 )) && echo yes",
        "echo $((3 > 2))",
        "for ((i=0; i>3; i++)); do echo; done",
        "if (( n > 3 )); then echo; elif (( n > 2 )); then echo; fi",
        "until (( i > 30 )); do sleep 1; done",
        "while (( i > 3 )); do ls; done",
        "if ! (( n > 3 )); then echo; fi",
        "! (( a > 3 )) || ls",
        "if ls; then (( n > 3 )) && ls; else (( n > 4 )); fi",
        "for i in 1 2; do (( i > 1 )) && ls; done",
        "if (( $(gh pr list --state open --json number --jq length) > 0 )); then echo open; fi",
        r#"x=$(if (ls); then echo a; fi); echo "$x""#,
        "ls 2>&1 >/dev/null",
        "ls >&2",
        "exec 3>&1",
        r#"awk '$1 > 3 {print > "/dev/stderr"}' a"#,
        "jq '.a > 3' a.json",
        "diff <(ls a) <(ls b)",
        "case $x in rm) echo a;; *) echo b;; esac",
        "x=$(case $a in b) echo c;; esac); echo $x",
        "f() { ls; }; f",
        "a=(rm mv); echo ${a[0]}",
        "command -v rm",
        "which rm",
        "sed -n 1,5p a",
        "sed 's/-i/x/' a",
        r#"find . -name "*.rm""#,
        "test -f a",
        r"echo $'a\n> b'",
        r#"grep -r "x" . | sort > /tmp/x"#,
    ]);
}

#[test]
fn scratch_files_go_through() {
    allowed(&[
        "echo x > /tmp/a",
        "mkdir -p /tmp/w && cd /tmp/w && echo x > a && rm a && git init -q . && git commit -qm x",
        "S=/private/tmp/s; cat > $S/a <<E\nx\nE",
        r#"W=$(mktemp -d); cp -R . $W/copy; rm -rf "$W""#,
        "cp a.md /tmp/",
        "sed -i '' s/a/b/ /tmp/a",
        "sed -i.bak -e s/a/b/ /tmp/a",
        r#"cd "$(cat /tmp/where)" && echo x > a"#,
        "find /tmp/w -name x -delete",
    ]);
    // The folder is known from where Claude is.
    assert_eq!(in_folder("/tmp/w", "echo x > a"), Found::Nothing);
    // Its memory, and a temporary folder from the session's own variables.
    allowed(&[
        r#"rm -f "$unknown""#,
        "cd /tmp/w && patch -p1 <a.diff",
        "echo x >> ~/.claude/projects/-work-app/memory/a.md",
        "M=~/.claude/projects/-work-app/memory; rm $M/a.md",
    ]);
    refused(&["echo x > /scratch/me/a"]);
    for command in ["echo x > $TMPDIR/a", "echo x > /scratch/me/a"] {
        assert_eq!(found(&of(command), &with(&[("TMPDIR", "/scratch/me/")])), Found::Nothing, "{command}");
    }
}

/// In doubt, as with half a command.
#[test]
fn what_is_no_whole_command_goes_through() {
    allowed(&["", r#"echo "unfinished"#, "echo $(", "cat <<EOF", "((", "`", "${", "'", r"\", ")", "echo x >", "a=("]);
}

/// How the same is written otherwise.
#[test]
fn other_ways_to_say_it_are_known() {
    refused(&[
        "cp --target-directory=src /tmp/a",
        "cp -t --target-directory= /tmp/a",
        "mv -t /tmp a",
        "rsync -a /tmp/a src/",
        "install -m 755 /tmp/a b",
        "find src -name x -exec rm {} +",
        r"find src -exec ls {} \; -exec rm {} \;",
        r"find src -exec ls {} + -o -name x -execdir rm {} \;",
        "env -S 'rm a'",
        "env -S'rm a'",
        "env -iS 'A=1 rm' a",
        "env -u HOME --split-string='B=1 rm' a",
        "env --split-string 'bash -c' 'rm a'",
        "env -S '-i rm a'",
        "env -S '-S \"rm a\"'",
        r"env -S 'r\m a'",
        r#"sudo env -S "sh -c" "echo 'x' > a""#,
        // A cd in what it runs is only for that.
        r"find src -delete -exec cd /tmp \;",
        r"find src -delete -exec env cd $x \;",
        r"find src -delete -exec find /tmp -exec cd /tmp \; \;",
        r"find src -exec cd /tmp \; ; rm a",
        "find . -execdir mv {} /tmp \\;",
        "perl -i.bak -pe s/a/b/ a.ts",
        "sed -i '' -f /tmp/script a.ts",
        "sed -i.bak --expression=s/a/b/ a.ts",
        "bash -s < /tmp/a <<< 'rm a'",
        "bash <<< 'rm a'",
        "sudo -u me nice -n 5 rm a",
        "stdbuf -oL tee a",
        "poetry run python -c \"open('a', 'w')\"",
        "xargs -I{} -n 1 rm {}",
        "pushd src; rm a",
        "export D=src; rm $D/a",
        "read name; echo x > src/$name",
        "echo x &>> a",
        "git push origin app-v1",
        "git push origin 1",
        "git --git-dir /work/.git --work-tree /work commit -m x",
    ]);
    allowed(&[
        "cp -t /tmp a",
        "rsync -a src/ me@there:src/",
        "find . -exec grep -l x {} +",
        r"find /tmp/w -exec ls {} \; -exec rm {} \;",
        "env -S 'ls -l' a",
        "env -S 'echo' 'it'\\''s > there; rm a'",
        "env -u HOME ls",
        "env -S",
        "env -S 'echo a > b'",
        "env -S 'echo a; rm b'",
        "env -C /tmp -S 'rm a'",
        "sed -e s/a/b/ -n a.ts",
        "bash src/script.sh rm a",
        "patch --dry-run -p1 < /tmp/a.diff",
        "uv run pytest",
        "xargs",
        "python3 -m json.tool a.json",
        "perl -pe s/a/b/ a.ts",
        "git push origin refs/tags/x",
        "git push origin 1.2.3",
        "git revert --abort",
        "cd ~/.claude/plans && echo x > a",
        "D=$(mktemp -d /tmp/x.XXXX); echo x > $D/a",
    ]);
}
