From your lead: you are a worker of <lead>, in a tab of its worktree, on branch <type>/<slug> of
<project>. The lead owns the topic; you do one part of it. Read CLAUDE.md, and the
AGENTS.md of every folder you touch, first.

## Your part

<What to do, in one or two sentences, and what the topic is about in one.>

## What we know

<What has been found or ruled out, and the files worth reading.>

## Done looks like

<What's true when it's finished, or what to answer.>

## Rules

- <You change no files. / Your files are <paths>, tests included: change only those.
  Commit them yourself on this branch, with a conventional commit message and only your
  paths: `git add <paths> && git commit -m '<message>' -- <paths>`, never `git add -A`
  or `git commit -a`. If you need a change in another file, ask the lead.> Others work
  in this same folder, so run tests only on your own files.
- Try things out in one copy of the repo in your scratchpad, and delete it with its build folder before
  your report, by `rm -rf` and its full path, written out.
- Never push, merge, switch branches, or touch the pull request: the lead does.
- Don't start workers of your own, or message anyone.
- Never put secrets, keys or private data into commits, logs or messages.
- If you need a decision, end your turn with the question as your last message.
  The lead reads it here and answers.

End your turn with your report as your last message, in a few lines: what you did
or found, the commits, what you ran with the results, and what you didn't.
