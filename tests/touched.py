#!/usr/bin/env python3
"""Which checks go with a change, the nearest first: for tests/run.sh --touched.

    touched.py <since> <main>     both are commits that HEAD has

What changed is what differs from both: what came in from main was checked there, and what was pushed before had its turn.
It prints "rust" if the panes' program changed, and then "<test>:<check> <round>", a round for each dozen:

    round 0     those that read the repo's own files, as any change can break them
    from 1 on   by how much a check's text has in common with the changed lines: the words of both, and a word that few checks
                have counts for more. A check that was changed itself is far in front

So there is no list to keep. On the failures that CI had seen until this was written, that was better than going by which
script calls which: tests/before-push.sh says what it's for.
"""
import math
import re
import subprocess
import sys

A_ROUND = 12
# Of the nearest one's score. The furthest of those failures had a quarter of it.
AT_LEAST = 0.2


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True, errors="replace").stdout


def code(text):
    return "\n".join(line for line in text.split("\n") if not line.lstrip().startswith("#"))


def words(text):
    return {word for word in re.findall(r"--\w[\w-]*|[A-Za-z_][\w-]*\w", code(text)) if len(word) > 2}


def functions(text):
    """Each function's text, and what stands outside of them."""
    found, rest, name = {}, [], None
    for line in text.split("\n"):
        begins = re.match(r"([A-Za-z_]\w*)\(\) *[{(]", line)
        if begins:  # also if the one before it ended in the middle of a line
            name = begins[1]
            found[name] = line
            if re.search(r"[})]\s*(#.*)?$", line):
                name = None
        elif name is not None:
            found[name] += "\n" + line
            if re.match(r"[})]", line):
                name = None
        else:
            rest.append(line)
    return found, "\n".join(rest)


def whole(name, own, variables, seen):
    """A function's text, with that of the functions and the variables of its file that it uses."""
    seen.add(name)
    text = own[name]
    for word in dict.fromkeys(re.findall(r"\w+", text)):
        if word in own and word not in seen:
            text += "\n" + whole(word, own, variables, seen)
        elif word in variables and word not in seen:
            seen.add(word)
            text += "\n" + variables[word]
    return text


checks = {}
for path in git("ls-files", "tests/test-*.sh").split():
    with open(path, encoding="utf-8", errors="replace") as file:
        own, outside = functions(file.read())
    variables = {line.split("=")[0]: line for line in re.findall(r"^\w+=.*", outside, re.M)}
    # `check <name>`, `checks <name>...`, or `for name in <name>...; do check "$name"; done`, also over several lines.
    calls = re.findall(r"^checks? ((?:\\\n|.)*)|^for name in ([^;]*); do check", outside, re.M)
    named = set(re.findall(r"\w+", " ".join(one + " " + other for one, other in calls)))
    for name in own:
        if name in named:
            checks[f"{path[len('tests/test-'):-len('.sh')]}:{name}"] = whole(name, own, variables, set())

changed = set(git("diff", "--name-only", sys.argv[1], "HEAD").splitlines()) & set(git("diff", "--name-only", sys.argv[2], "HEAD").splitlines())
if any(re.fullmatch(r"dashboard/(src/.*|Cargo\..*|rustfmt\.toml)|agents/.*\.rs", path) for path in changed):
    print("rust")
lines = []
for path in sorted(changed):
    if not path.endswith(".md"):  # round 0 looks at those
        lines += [path, *(line[1:] for line in git("diff", "-U0", sys.argv[1], "HEAD", "--", path).splitlines() if re.match(r"[+-](?![+-]{2} )", line))]
change = words("\n".join(lines))

# One that reads files of the repo. Not one that reads a single script, which is about that, or copies the checkout to run it.
reads = re.compile(r"\b(grep|sed|awk|cat|head|jq|cksum|cmp|diff|for \w+ in)\b[^;|&\n]*\$root\"?/(?!tests/|[\w./-]*\.sh\b)|\$root/[\w./*-]*\.md\b|ls-files(?!.*\btar\b)")
first = [name for name, text in checks.items() if reads.search(text)]

has = {name: words(text) for name, text in checks.items()}
often = {}
for some in has.values():
    for word in some:
        often[word] = often.get(word, 0) + 1
score = {name: sum(math.log(len(has) / often[word]) for word in some & change) / math.sqrt(len(some) or 1) for name, some in has.items()}
least = AT_LEAST * max(score.values(), default=0)
near = sorted((name for name in checks if name not in first and score[name] > least), key=lambda name: (-score[name], name))

for name in first:
    print(name, 0)
for place, name in enumerate(near):
    print(name, 1 + place // A_ROUND)
