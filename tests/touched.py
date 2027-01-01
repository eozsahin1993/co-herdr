#!/usr/bin/env python3
"""Which checks go with a change, the nearest first: for tests/run.sh --touched.

    touched.py <since> <main>     both are commits that HEAD has

What changed is what differs from both: what came in from main was checked there, and what was pushed before had its turn.
It prints "rust" if the program or one of Heel's scripts changed, "tools" if something changed that tests/checks/ is about, and then
"<test>:<check> <round>", a round for each dozen:

    round 0     those that read the repo's own files, as any change can break them
    from 1 on   by how much a check's text has in common with the changed lines: the words of both, and a word that few checks
                have counts for more. A check that was changed itself is far in front

So there is no list to keep. On the failures that CI had seen until this was written, that was better than going by which
script calls which: tests/before-push.sh says what it's for.

    touched.py --left-out <since>

A slow test file that is about one script says so at its top, with "CI runs it only when that has changed" and the script. After
"with" it can name other files that it depends on, with a *, such as the part of the panes' program behind settings.sh. This
prints "<test> <script> <checks>" for each that has nothing to do with what changed since that commit: not the script, nor what it
sources or calls or what calls it, nor the test file, what that sources, or another script that it runs, with what that one
sources. Nor how all tests are run. They are left out by tests/run.sh, and here above.
"""
import fnmatch
import math
import os.path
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


def name_of(path):
    return path[len("tests/test-"):-len(".sh")]


def sources(path):
    """The files that one sources, and those that they do."""
    found, more = set(), [path]
    while more:
        for other in re.findall(r"^\s*# shellcheck source=(\S+)", read(more.pop()), re.M):
            if other not in found:
                found.add(other)
                more.append(other)
    return found


def read(path):
    if not os.path.isfile(path):
        return ""
    with open(path, encoding="utf-8", errors="replace") as file:
        return file.read()


def changes(since):
    """The files that differ from that commit. Of a renamed one both names, as something may still go by the old one."""
    return set(git("diff", "--name-only", "--no-renames", since, "HEAD").splitlines())


def before(since, path):
    return subprocess.run(["git", "show", f"{since}:{path}"], capture_output=True, text=True, errors="replace").stdout


# How any of them is run.
HARNESS = (".github/workflows/checks.yml", "tools/run.sh", "tools/src/as_merged.rs", "tests/run.sh", "tests/touched.py", "tests/fakes/*",
           "tests/stand-in.sh", "dashboard/src/tests/stand_in/*")


def left_out(since):
    """Each such test file that nothing changed for, and its script."""
    changed = changes(since)
    if any(fnmatch.filter(changed, one) for one in HARNESS):
        return {}
    # Also those that are gone by now.
    scripts = [path for path in {*git("ls-files").splitlines(), *changed} if re.search(r"\.sh$|^bin/heel$", path) and not path.startswith("tests/")]
    found = {}
    for path in git("ls-files", "tests/test-*.sh").split():
        about = re.search(r"^# .*CI runs it only when that has changed.*: (\S+)(?: with (.+))?$", read(path), re.M)
        if not about:
            continue
        script = about[1]
        # By its name in the text: too many rather than too few. lib.sh is for all tests, so what it names says nothing.
        text = "\n".join(code(read(one)) for one in {path, script, *sources(path)} - {"tests/lib.sh"})
        calls = {other for other in scripts if re.search(rf"\b{re.escape(os.path.basename(other))}\b", text)}
        called = {other for other in scripts if re.search(rf"\b{re.escape(os.path.basename(script))}\b", code(read(other) or before(since, other)))}
        inside = {other for one in {path, script, *calls} for other in sources(one)}
        for one in (about[2] or "").split():
            inside.update(fnmatch.filter(changed, one))
        if os.path.isfile(script) and not changed & {path, script, *calls, *called, *inside}:
            found[path] = script
    return found


checks = {}
for path in git("ls-files", "tests/test-*.sh").split():
    own, outside = functions(read(path))
    variables = {line.split("=")[0]: line for line in re.findall(r"^\w+=.*", outside, re.M)}
    # `check <name>`, `checks <name>...`, or `for name in <name>...; do check "$name"; done`, also over several lines.
    calls = re.findall(r"^checks? ((?:\\\n|.)*)|^for name in ([^;]*); do check", outside, re.M)
    named = set(re.findall(r"\w+", " ".join(one + " " + other for one, other in calls)))
    for name in own:
        if name in named:
            checks[f"{name_of(path)}:{name}"] = whole(name, own, variables, set())


if sys.argv[1] == "--left-out":
    for path, script in left_out(sys.argv[2]).items():
        print(name_of(path), script, sum(name.startswith(name_of(path) + ":") for name in checks))
    sys.exit()

out = {name_of(path) for path in left_out(sys.argv[2])}
wanted = {name: text for name, text in checks.items() if name.split(":")[0] not in out}
changed = changes(sys.argv[1]) & changes(sys.argv[2])
# The tests in Rust run the scripts too: those in dashboard/tests/real/ and program/, which also read what Claude Code and herdr go by.
# What bin/installed.sh and lock.sh say is in Rust too, and its tests hold both to the same. And dashboard/tests/sources/ reads them all.
programs = r"dashboard/((src|tests)/.*|Cargo\..*)|rustfmt\.toml|agents/.*\.rs"
scripts = r"(dashboard|agents|bin)/[^/]+\.sh|bin/heel|skills/.*\.(sh|md)|herdr-plugin\.toml|install\.sh|tests/(fakes/.*|stand-in\.sh)"
if any(re.fullmatch(programs, path) or os.path.isdir("dashboard/tests") and re.fullmatch(scripts, path) for path in changed):
    print("rust")
if any(re.fullmatch(r"(tools|tests/checks|release|\.github)/.*|rustfmt\.toml", path) for path in changed):
    print("tools")
lines = []
for path in sorted(changed):
    if not path.endswith(".md"):  # round 0 looks at those
        lines += [path, *(line[1:] for line in git("diff", "-U0", sys.argv[1], "HEAD", "--", path).splitlines() if re.match(r"[+-](?![+-]{2} )", line))]
change = words("\n".join(lines))

# One that reads files of the repo. Not one that reads a single script, which is about that, or copies the checkout to run it.
reads = re.compile(r"\b(grep|sed|awk|cat|head|jq|cksum|cmp|diff|for \w+ in)\b[^;|&\n]*\$root\"?/(?!tests/|[\w./-]*\.sh\b)|\$root/[\w./*-]*\.md\b|ls-files(?!.*\btar\b)")
first = [name for name, text in wanted.items() if reads.search(text)]

has = {name: words(text) for name, text in wanted.items()}
often = {}
for some in has.values():
    for word in some:
        often[word] = often.get(word, 0) + 1
score = {name: sum(math.log(len(has) / often[word]) for word in some & change) / math.sqrt(len(some) or 1) for name, some in has.items()}
least = AT_LEAST * max(score.values(), default=0)
near = sorted((name for name in wanted if name not in first and score[name] > least), key=lambda name: (-score[name], name))

for name in first:
    print(name, 0)
for place, name in enumerate(near):
    print(name, 1 + place // A_ROUND)
