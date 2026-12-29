# What a tool call of a coordinator would change, for guard.sh: prints it in a few words, or
# nothing if it's fine. Reads the lines guard.sh writes: the event, the tool, its folder, the
# file it edits, and then the command.
#
# It reads a command as a shell does, as far as needed to tell a command from text: quotes,
# here-documents, $(...), subshells, variables set in the command itself, and cd. So a brief
# that talks about `rm` or `>` is only text. What it can't tell, such as a path from a
# variable it doesn't know, it lets through, except for sed -i and the like.
#
# Any awk has to run this: no gensub, no length of an array, no arrays of arrays.

BEGIN {
  U = "\001"  # stands for what can't be known, such as the output of a command
  Q = "[\"']"
  YOURSELF = "^[ \t\n]*/(heel" (old_command ? "|" old_command : "") ")[ \t\n]+yourself([ \t\n\001]|$)"  # guard.sh says that one
  home = ENVIRON["HOME"]
  free[++nfree] = "/tmp/"; free[++nfree] = "/private/tmp/"
  free[++nfree] = "/var/tmp/"; free[++nfree] = "/private/var/tmp/"
  free[++nfree] = "/var/folders/"; free[++nfree] = "/private/var/folders/"
  free[++nfree] = "/dev/"
  if (ENVIRON["TMPDIR"] ~ /^\/./) free[++nfree] = tidy(ENVIRON["TMPDIR"]) "/"
  if (ENVIRON["CLAUDE_CODE_TMPDIR"] ~ /^\/./) free[++nfree] = tidy(ENVIRON["CLAUDE_CODE_TMPDIR"]) "/"
  free[++nfree] = home "/.claude/plans/"
  words("if then elif else do while until ! { } fi done time coproc", RESERVED)
  words("sudo command builtin exec env nohup nice timeout gtimeout stdbuf caffeinate", WRAPPER)
  words("rm unlink shred truncate touch tee sponge", ALL_ARGS)
  words("cp ln install rsync", LAST_ARG)
  words("bash sh zsh dash ksh", SHELL)
}
NR == 2 { tool = $0; next }
NR == 3 { dir = $0; next }
NR == 4 { file = $0; next }
NR > 4 { text = text (NR > 5 ? "\n" : "") $0 }
END {
  if (file != "") { change(file, tool); report() }
  queue(text, dir)
  for (job = 1; job <= jobs && found == ""; job++) {
    N = split(JOB[job], C, ""); P = 1; dir = JOB_DIR[job]; pending = given = 0
    while (P <= N && found == "") list("")
  }
  report()
}
function report() { if (found != "") { gsub(/[\001-\037]+/, " ", found); print substr(found, 1, 120) } else if (merges != "") print "merge" merges; exit }
function words(text, set,   i, n, list) { n = split(text, list, " "); for (i = 1; i <= n; i++) set[list[i]] = 1 }
function queue(text, where) { if (text != "" && jobs < 50) { JOB[++jobs] = text; JOB_DIR[jobs] = where } }

# --- Paths ---

# tidy <path>: without . and .. and double slashes.
function tidy(path,   i, n, part, out, m) {
  n = split(path, part, "/"); m = 0
  for (i = 1; i <= n; i++) {
    if (part[i] == "" || part[i] == ".") continue
    if (part[i] == "..") { if (m > 0) m--; continue }
    out[++m] = part[i]
  }
  path = ""
  for (i = 1; i <= m; i++) path = path "/" out[i]
  return path
}
# full <path>: from the root. One that begins with something unknown, or is in an unknown folder, is unknown.
function full(path) {
  if (path ~ /^\001/ || (path !~ /^\// && dir ~ /^\001/)) return U
  return tidy(path ~ /^\// ? path : dir "/" path)
}
# is_free <full path>: whether a coordinator may write there: temporary folders, and its memory.
function is_free(path,   i) {
  for (i = 1; i <= nfree; i++) if (index(path "/", free[i]) == 1) return 1
  i = home "/.claude/projects/"
  return index(path, i) == 1 && substr(path, length(i) + 1) ~ /^[^\/]+\/memory(\/|$)/
}
# change <path> <how>: that would be written. sure: also refuse a path that can't be known.
function change(path, how, sure) {
  if (path == "" || found != "") return
  if (full(path) == U) { if (sure) found = how; return }
  if (!is_free(full(path))) found = how " " path
}

# --- Reading the command ---

# list <)>: reads commands until that, or to the end. Each has its words in W[d, 1..NW[d]].
function list(term,   d, c, w) {
  d = ++depth; NW[d] = HERE[d] = CASES[d] = TEST[d] = 0; STRING[d] = ""
  while (P <= N && found == "") {
    c = C[P]
    if (c == " " || c == "\t" || c == "\r") P++
    else if (c == "\\" && C[P + 1] == "\n") P += 2
    else if (TEST[d] && c ~ /[<>&|()\n]/) P++  # [[ a > b ]]
    else if (c == "\n") { finish(d); P++; bodies() }
    else if (c == "#") while (P <= N && C[P] != "\n") P++
    else if (c == "&" && C[P + 1] == ">") { P += (C[P + 2] == ">" ? 3 : 2); change(next_word(), ">") }
    else if (c == ";" || c == "|" || c == "&") { finish(d); P++ }
    else if (c == "(" && C[P + 1] == "(" && (starts(d) || W[d, 1] == "for")) arithmetic()
    else if (c == "(" && !starts(d)) { while (++P <= N && C[P] == " "); if (C[P] == ")") P++; NW[d] = 0 }  # f() { ...; }
    else if (c == "(") { P++; subshell() }
    else if (c == ")") {
      finish(d); P++
      if (term == ")" && CASES[d] <= 0) break
    }
    else if (c == "<" && C[P + 1] != "(") input_from(d)
    else if (c == ">" && C[P + 1] != "(") {
      P++
      if (C[P] == ">" || C[P] == "|") P++
      if (C[P] == "&" && C[P + 1] ~ /[-0-9]/) { P++; word() }
      else { if (C[P] == "&") P++; change(next_word(), ">") }
    }
    else {
      w = word()
      if (w ~ /^[0-9]+$/ && C[P] ~ /[<>]/) continue  # 2>
      W[d, ++NW[d]] = w
      if (NW[d] == 1 || W[d, NW[d] - 1] in RESERVED) { if (w == "[[") TEST[d] = 1 }
      if (w == "]]") TEST[d] = 0
    }
  }
  finish(d)
  depth--
}
# starts <depth>: whether a command begins here: nothing before it, or only a word such as if or while.
function starts(d) { return NW[d] == 0 || W[d, NW[d]] in RESERVED }
function subshell(   was) { was = dir; list(")"); dir = was }
function next_word() { while (C[P] == " " || C[P] == "\t") P++; return word() }
# arithmetic: past ((...)).
function arithmetic(   open) {
  open = 0
  for (; P <= N; P++) {
    if (C[P] == "(") open++
    else if (C[P] == ")" && --open == 0) { P++; return }
  }
}
# input_from: <, <<, <<<. A here-document's text comes after the end of the line.
function input_from(d,   strip) {
  P++
  if (C[P] != "<") { if (C[P] == "&" || C[P] == ">") P++; next_word(); return }
  P++
  if (C[P] == "<") { P++; STRING[d] = next_word(); return }
  strip = (C[P] == "-"); if (strip) P++
  HERE[d] = ++pending; STRIP[pending] = strip; USE[pending] = ""
  literal = 1; END_WORD[pending] = next_word(); literal = 0
}
# bodies: the here-documents that begin on this line. Only what a shell or a script reads counts.
function bodies(   line, body, start, bare) {
  while (given < pending) {
    given++; body = ""
    while (P <= N) {
      line = ""
      while (P <= N && C[P] != "\n") line = line C[P++]
      P++
      bare = line
      if (STRIP[given]) sub(/^\t+/, "", bare)
      if (bare == END_WORD[given]) break
      if (USE[given] != "") body = body line "\n"
    }
    if (USE[given] == "shell") queue(body, dir)
    else if (USE[given] == "code") code(body, ARGS[given])
  }
}

# word: the next one, with its quotes taken off and the variables it knows filled in.
function word(   out, c, start) {
  out = ""; start = P
  while (P <= N) {
    c = C[P]
    if (c ~ /[ \t\r\n;&|]/ || c == ")") break
    if (c == "<" || c == ">") {
      if (C[P + 1] != "(" || out != "") break
      P += 2; subshell(); out = U; continue
    }
    if (c == "(") {
      if (out !~ /=$/) break
      P++; quiet++; subshell(); quiet--; out = out U; continue  # a=(...)
    }
    if (c == "\\") { if (C[P + 1] != "\n") out = out C[P + 1]; P += 2 }
    else if (c == "'") { for (P++; P <= N && C[P] != "'"; P++) out = out C[P]; P++ }
    else if (c == "\"") out = out quoted()
    else if (c == "$" && C[P + 1] == "'") {
      for (P += 2; P <= N && C[P] != "'"; P++) { if (C[P] == "\\") P++; out = out C[P] }
      P++
    }
    else if (c == "$" && C[P + 1] == "\"") P++
    else if (c == "$" && !literal) out = out dollar()
    else if (c == "`" && !literal) out = out backticks()
    else if (c == "~" && (P == start || out ~ /^[A-Za-z_][A-Za-z0-9_]*=$/) && C[P + 1] ~ /^[\/ \t\n;&|)]?$/) { out = out home; P++ }
    else { out = out c; P++ }
  }
  if (P == start) P++  # never stand still
  return out
}
function quoted(   out, c) {
  out = ""
  for (P++; P <= N && C[P] != "\"";) {
    c = C[P]
    if (c == "\\") { if (C[P + 1] !~ /["\\$`\n]/) out = out c; if (C[P + 1] != "\n") out = out C[P + 1]; P += 2 }
    else if (c == "$" && !literal) out = out dollar()
    else if (c == "`" && !literal) out = out backticks()
    else { out = out c; P++ }
  }
  P++
  return out
}
function dollar(   name, open, c, rest) {
  c = C[P + 1]
  if (c == "(" && C[P + 2] == "(") { P++; arithmetic(); return "0" }
  if (c == "(") { P += 2; output = U; subshell(); name = output; output = U; return name }
  if (c == "{") {
    open = 0; name = ""
    for (P++; P <= N; P++) {
      if (C[P] == "{") { if (open++ == 0) continue }
      else if (C[P] == "}" && --open == 0) { P++; break }
      name = name C[P]
    }
    if (match(name, /^[A-Za-z_][A-Za-z0-9_]*/) == 0) return U
    rest = substr(name, RLENGTH + 1); name = value(substr(name, 1, RLENGTH))
    if (rest ~ /^:?-/ && (name == U || name == "")) { sub(/^:?-/, "", rest); gsub(/["']/, "", rest); return rest ~ /[$`]/ ? U : rest }
    return name
  }
  if (c ~ /[A-Za-z_]/) {
    name = ""
    for (P++; C[P] ~ /^[A-Za-z0-9_]$/; P++) name = name C[P]
    return value(name)
  }
  if (c ~ /^[0-9@*#?$!-]$/) { P += 2; return U }
  P++
  return "$"
}
function value(name) {
  if (name == "PWD") return dir
  if (name in V) return V[name]
  return name in ENVIRON ? ENVIRON[name] : U
}
function backticks(   out) {
  out = ""
  for (P++; P <= N && C[P] != "`"; P++) { if (C[P] == "\\") P++; out = out C[P] }
  P++
  if (!quiet) queue(out, dir)
  return U
}

# --- Judging one command ---

# finish: the command read so far is complete.
function finish(d,   i, w, name) {
  n = 0
  for (i = 1; i <= NW[d]; i++) {
    w = W[d, i]
    if (n == 0) {
      if (w in RESERVED) continue
      if (w == "case") { CASES[d]++; break }
      if (w == "esac") { CASES[d]--; break }
      if (w == "for" || w == "select") { V[W[d, i + 1]] = (i + 3 <= NW[d] ? W[d, i + 3] : U); break }
      if (w ~ /^[A-Za-z_][A-Za-z0-9_]*=/) {
        if (i == NW[d]) set_variable(w)
        else if (W[d, i + 1] ~ /^[A-Za-z_][A-Za-z0-9_]*=/) set_variable(w)
        continue
      }
    }
    A[++n] = w
  }
  A[n + 1] = ""
  if (n > 0 && !quiet && found == "") judge(HERE[d], STRING[d])
  NW[d] = HERE[d] = TEST[d] = 0; STRING[d] = ""
}
function set_variable(w,   at) { at = index(w, "="); V[substr(w, 1, at - 1)] = substr(w, at + 1) }
function shift(count,   i) { n -= count; for (i = 1; i <= n; i++) A[i] = A[i + count]; A[n + 1] = "" }
function has(pattern,   i) { for (i = 2; i <= n; i++) if (A[i] ~ pattern) return 1; return 0 }
# plain <from>: the arguments from there that are no options, in B[1..m].
function plain(from,   i, rest) {
  m = 0
  for (i = from; i <= n; i++) {
    if (A[i] == "--" && !rest) rest = 1
    else if (rest || A[i] !~ /^-./) B[++m] = A[i]
  }
}

function judge(here, string,   cmd, i, into) {
  for (;;) {
    cmd = A[1]; sub(/^.*\//, "", cmd)
    if (cmd in WRAPPER) {
      i = 1
      while (n > i && (A[i + 1] ~ /^-/ || A[i + 1] ~ /^[A-Za-z_][A-Za-z0-9_]*=/)) i += (A[i + 1] ~ /^-[nugkS]$/ ? 2 : 1)
      if (cmd ~ /timeout$/) i++
    }
    else if (cmd == "xargs") {
      i = 1
      while (n > i && A[i + 1] ~ /^-/) i += (A[i + 1] ~ /^-[IJnPLsdEaR]$/ ? 2 : 1)
      A[++n] = U
    }
    else if ((cmd == "uv" || cmd == "poetry") && A[2] == "run") i = 2
    else break
    if (i >= n) return
    shift(i)
  }
  # Lifting the guard is the user's: not by giving it a message, nor by typing one in a pane.
  if (cmd == "guard.sh" || ((cmd in SHELL || cmd ~ /^([.]|source)$/) && has("(^|/)guard[.]sh$"))) { found = "the guard is not yours to run"; return }
  if (cmd == "herdr") {
    # Only a text that begins with it: a brief may talk about it. pane run joins its arguments.
    for (i = 2; i <= n; i++) if ((A[i] " " A[i + 1]) ~ YOURSELF && A[i] ~ /[^ \t\n]/) found = "only the user types /heel yourself"
    return
  }
  if (cmd ~ /^(echo|printf)$/) {
    i = 2; while (A[i] ~ /^-[neE]+$/ && i <= n) i++
    if (cmd == "printf" && A[i] ~ /^%s/) i++
    if ((A[i] " " A[i + 1]) ~ YOURSELF) output = "/heel yourself"
    return
  }
  if (cmd == "find") {
    into = A[2] ~ /^-/ ? "." : A[2]
    if (has("^-delete$")) change(into, "find -delete")
    for (i = 2; i < n; i++) if (A[i] ~ /^-(exec|execdir|ok|okdir)$/) {
      shift(i)
      for (i = 1; i <= n; i++) { if (A[i] == "{}") A[i] = into; if (A[i] == ";" || A[i] == "+") n = i - 1 }
      judge(0, "")
      return
    }
    return
  }

  if (cmd == "cd" || cmd == "pushd") { plain(2); dir = m == 0 ? home : full(B[1]) }
  else if (cmd ~ /^(export|local|declare|typeset|readonly)$/) { for (i = 2; i <= n; i++) if (A[i] ~ /^[A-Za-z_][A-Za-z0-9_]*=/) set_variable(A[i]) }
  else if (cmd == "read") { plain(2); for (i = 1; i <= m; i++) V[B[i]] = U }
  else if (cmd == "mktemp") output = has("^/") ? A[n] : "/tmp/mktemp"
  else if (cmd == "pwd") output = dir
  else if (cmd == "eval") { into = ""; for (i = 2; i <= n; i++) into = into A[i] " "; queue(into, dir) }
  else if (cmd in SHELL) shell_code(here, string)
  else if (cmd in ALL_ARGS) { plain(2); for (i = 1; i <= m; i++) change(B[i], cmd) }
  else if (cmd in LAST_ARG || cmd == "mv") copy(cmd)
  else if (cmd == "dd") { for (i = 2; i <= n; i++) if (A[i] ~ /^of=/) change(substr(A[i], 4), "dd") }
  else if (cmd == "patch") { if (!has("^(--dry-run|-C)$")) change(".", "patch", 1) }
  else if (cmd == "sed" || cmd == "gsed") in_place_sed()
  else if (cmd ~ /^g?awk$/) { if (A[2] == "-i" && A[3] == "inplace") { plain(5); for (i = 1; i <= m; i++) change(B[i], "awk -i inplace", 1) } }
  else if (cmd == "git") git()
  else if (cmd == "gh") gh()
  else if (cmd ~ /^(python[0-9.]*|node|ruby|perl|php|bun)$/) script(cmd, here, string)
}
function copy(cmd,   i, into) {
  for (i = 2; i < n; i++) if (A[i] == "-t") { into = A[i + 1]; A[i + 1] = "-" }
  for (i = 2; i <= n; i++) if (A[i] ~ /^--target-directory=/) { into = A[i]; sub(/^[^=]*=/, "", into) }
  plain(2)
  if (into != "") change(into, cmd)
  else if (m > 1 && !(cmd == "rsync" && B[m] ~ /^[^\/]*:/)) change(B[m], cmd)
  if (cmd == "mv") for (i = 1; i < m + (into != ""); i++) if (B[i] != "-") change(B[i], cmd)
}
function in_place_sed(   i, inside, given_script) {
  m = 0
  for (i = 2; i <= n; i++) {
    if (A[i] ~ /^(-[nErsuz]*i|--in-place)/) {
      inside = 1
      if (A[i] ~ /i$/ && A[i + 1] ~ /^(\.[A-Za-z~]+)?$/) i++  # BSD's -i ''
    }
    else if (A[i] ~ /^(-[nErsuz]*[ef]|--expression|--file)$/) { given_script = 1; i++ }
    else if (A[i] ~ /^(-[ef]|--expression=|--file=)/) given_script = 1
    else if (A[i] !~ /^-./) B[++m] = A[i]
  }
  if (inside) for (i = given_script ? 1 : 2; i <= m; i++) change(B[i], "sed -i", 1)
}
function git(   i, was, sub_, refs) {
  was = dir
  for (i = 2; i <= n && A[i] ~ /^-/; i++) {
    if (A[i] == "-C") { i++; dir = full(A[i]) }
    else if (A[i] ~ /^(-c|--git-dir|--work-tree|--namespace)$/) i++
  }
  sub_ = A[i]
  if (sub_ ~ /^(commit|am|cherry-pick|revert|apply|rm|mv)$/) {
    if (!has("^--(abort|quit|skip|dry-run|check|stat|numstat|summary)$") && !is_free(dir)) found = "git " sub_
  }
  else if (sub_ == "push" && !has("^(-d|-n|--delete|--dry-run)$")) {
    # Taking a branch away and publishing a version's tag change no file.
    plain(i + 1); refs = 0
    for (i = 2; i <= m; i++) {
      if (B[i] == "tag" && i < m) { refs += 2; i++ }  # git push origin tag <name>
      else if (B[i] ~ /^(:.|refs\/tags\/|([A-Za-z-]+-)?v?[0-9]+(\.[0-9]+)+)/) refs++
    }
    if (refs < m - 1 || (refs == 0 && !has("^--tags$"))) found = "git push"
  }
  else if (sub_ == "rev-parse" && has("^--show-toplevel$")) output = dir
  dir = was
}
# A merge on GitHub: guard.sh looks whether each of these commits may be, if nothing else is refused. "none" for one that names none.
function gh(   i, at, commit) {
  for (i = 2; i < n; i++) {
    if (A[i] == "pr" && A[i + 1] == "merge") at = i
    if (A[i] == "stack" && A[i + 1] == "merge") { at = i; commit = "any" }  # it names none
    if (A[i] == "--match-head-commit") commit = A[i + 1]
  }
  for (i = 2; i <= n; i++) {
    if (A[i] ~ /^--match-head-commit=/) commit = substr(A[i], 21)
    if (A[2] == "api" && A[i] ~ /\/pulls\/[^\/]*\/merge$/ && has("^(-X|--method)?=?PUT$")) at = i
  }
  if (commit !~ /^([0-9a-f]+|any)$/) commit = "none"
  if (at && !has("^(--help|-h|--disable-auto)$")) merges = merges " " commit  # and the rest is read all the same
}

function shell_code(here, string,   i) {
  for (i = 2; i <= n; i++) {
    if (A[i] ~ /^-[a-z]*c$/) { queue(A[i + 1], dir); return }
    if (A[i] == "-s") break
    if (A[i] !~ /^[-+]/) return  # a script in a file
  }
  if (here) USE[here] = "shell"
  queue(string, dir)
}
function quoted_args(from,   args) { for (; from <= n; from++) args = args " '" A[from] "'"; return args }
function script(cmd, here, string,   i, args) {
  for (i = 2; i <= n; i++) {
    if (cmd == "perl" && A[i] ~ /^-[pnlaw0-9s]*i/) {
      for (; i <= n; i++) {
        if (A[i] ~ /^-[A-Za-z0-9]*[eE]$/) { i++; args = 1 }
        else if (A[i] !~ /^-/) { if (args) change(A[i], "perl -i", 1); args = 1 }
      }
      return
    }
    if (A[i] ~ /^-(c|r|p|pe|-eval|-print)$/ || A[i] ~ /^-[A-Za-z0-9]*[eE]$/) { code(A[i + 1], quoted_args(i + 2)); return }
    if (A[i] == "-") break
    if (A[i] !~ /^-/) return  # a script in a file
  }
  args = quoted_args(i + 1)
  if (here) { USE[here] = "code"; ARGS[here] = args }
  if (string != "") code(string, args)
}

# code <Python, JavaScript, Ruby or Perl> <its arguments, in quotes>: refuses if it writes a file outside the
# free folders, by the paths written in it. If it names none, a free one anywhere in it is taken for the one.
function code(text, args,   rest, call, name, literal_, known, any) {
  if (text !~ writes()) return
  rest = text
  while (match(rest, "[A-Za-z_][A-Za-z0-9_]*[ ]*=[ ]*[A-Za-z_.]*[(]?[rbuf]?" Q "[^\"'\n]+" Q)) {
    call = substr(rest, RSTART, RLENGTH); rest = substr(rest, RSTART + RLENGTH)
    name = call; sub(/[ ]*=.*/, "", name)
    known[name] = inside_quotes(call)
  }
  rest = text
  while (match(rest, "(open|openSync|writeFile|writeFileSync|appendFile|appendFileSync|createWriteStream|Path|remove|unlink|unlinkSync|rmtree|rmSync)[(][ ]*([rbuf]?" Q "[^\"'\n]+" Q "|[A-Za-z_][A-Za-z0-9_]*)|[A-Za-z_][A-Za-z0-9_]*[.](write_text|write_bytes|unlink)[(]")) {
    call = substr(rest, RSTART, RLENGTH); rest = substr(rest, RSTART + RLENGTH)
    if (call ~ /^open[(]/ && rest !~ ("^[ ]*,[ ]*(mode[ ]*=[ ]*)?" Q "[rbt]*[wax+]")) continue
    if (call ~ /^Path[(]/ && rest !~ /^[)][.](write_|unlink|touch|open[(].w)/) continue
    if (call ~ Q) literal_ = inside_quotes(call)
    else {
      name = call
      if (name ~ /[.](write_text|write_bytes|unlink)[(]$/) sub(/[.].*/, "", name); else sub(/^[^(]*[(][ ]*/, "", name)
      if (!(name in known)) continue
      literal_ = known[name]
    }
    if (literal_ ~ /[${]/) continue
    sub(/^~/, home, literal_)
    change(literal_, "a script that writes"); any = 1
  }
  if (any || found != "") return
  if (text ~ /tempfile|mkdtemp|TMPDIR|tmpdir/) return
  rest = args "\n" text
  while (match(rest, Q "[^\"'\n]+" Q)) {
    literal_ = inside_quotes(substr(rest, RSTART, RLENGTH)); rest = substr(rest, RSTART + RLENGTH)
    if (literal_ ~ /^[~\/]/) { sub(/^~/, home, literal_); if (is_free(full(literal_))) return }
  }
  found = "a script that writes files"
}
function inside_quotes(text) { sub("^[^\"']*" Q, "", text); sub(Q "$", "", text); return text }
function writes() {
  return "open[(][^\n]*,[ ]*(mode[ ]*=[ ]*)?" Q "[rbt]*[wax+][bt+]*" Q "|[.]write_(text|bytes)[(]|os[.](remove|unlink|rename|replace)[(]|shutil[.](copy|move|rmtree)" \
    "|(writeFile|appendFile|createWriteStream)|(unlink|rename|rm|copyFile|cp)Sync[(]|File[.](write|delete|rename)|FileUtils[.]|open[ (][^;\n]*,[ ]*" Q "[+]?[>]"
}
