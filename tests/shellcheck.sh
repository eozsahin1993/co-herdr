#!/usr/bin/env bash
# Print where ShellCheck is, in the version that all use: what one version warns about, another doesn't. So this Mac's own and
# GitHub's own don't count. It's got once from ShellCheck's releases, by its checksum, into the user's cache. If that can't be,
# it's the installed one, and this says so. For another version, change it here with the checksums of that release's .tar.xz.
set -euo pipefail
version=0.11.0
case $(uname -s)-$(uname -m) in
  Darwin-arm64) machine=darwin.aarch64 want=56affdd8de5527894dca6dc3d7e0a99a873b0f004d7aabc30ae407d3f48b0a79 ;;
  Darwin-x86_64) machine=darwin.x86_64 want=3c89db4edcab7cf1c27bff178882e0f6f27f7afdf54e859fa041fca10febe4c6 ;;
  Linux-aarch64|Linux-arm64) machine=linux.aarch64 want=12b331c1d2db6b9eb13cfca64306b1b157a86eb69db83023e261eaa7e7c14588 ;;
  Linux-x86_64) machine=linux.x86_64 want=8c3be12b05d5c177a04c29e3c78ce89ac86f1595681cab149b65b97c4e227198 ;;
  *) machine="" want="" ;;
esac
version_of() { "$1" --version 2>/dev/null | awk '$1 == "version:" { print $2 }'; }

folder="${XDG_CACHE_HOME:-$HOME/.cache}/shellcheck-$version"
if [[ -x $folder/shellcheck ]]; then echo "$folder/shellcheck"; exit 0; fi
if [[ $(version_of shellcheck) == "$version" ]]; then command -v shellcheck; exit 0; fi

if [[ -n $machine ]]; then
  temp=$(mktemp -d)
  trap 'rm -rf "$temp"' EXIT
  if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
  if curl -fsSL --retry 2 --connect-timeout 5 --max-time 60 -o "$temp/got" \
      "https://github.com/koalaman/shellcheck/releases/download/v$version/shellcheck-v$version.$machine.tar.xz" 2>/dev/null \
      && [[ $("${sum[@]}" <"$temp/got" | awk '{ print $1 }') == "$want" ]] && tar -xJf "$temp/got" -C "$temp"; then
    mkdir -p "$folder"
    # Into its place at once: another run may look for it meanwhile.
    cp "$temp/shellcheck-v$version/shellcheck" "$folder/new.$$" && mv -f "$folder/new.$$" "$folder/shellcheck"
    echo "$folder/shellcheck"; exit 0
  fi
fi
command -v shellcheck || { echo "shellcheck $version couldn't be got, and none is installed (brew install shellcheck, or apt install shellcheck)" >&2; exit 1; }
echo "note  shellcheck $version couldn't be got, so it's the installed $(version_of shellcheck): it may say something else than the one in CI" >&2
