# Installing

You need a Mac or Linux, a project on GitHub, and a Claude plan. There are two ways, and both end in the same install.

**If you have [herdr](https://herdr.dev/tui/)**, in a terminal:

```bash
herdr plugin install eozsahin1993/herdr-heel
```

herdr shows what the plugin runs, and asks. Then go to a pane in your project, and press [the key](commands.md#the-key) that it
offers you, or type `coh open`.

**If you don't**, this gets everything:

```bash
curl -fsSL https://raw.githubusercontent.com/eozsahin1993/herdr-heel/main/get.sh | bash
```

## What it does

Both run the same script, [`get.sh`](../get.sh). It looks at what you have, lists what it's going to do, and asks once. If you say
no, nothing has changed. As a plugin, it only asks if it needs more than co-herdr itself. Then it does only what is missing:

| What | Where |
|---|---|
| Claude Code | with its own installer |
| herdr, `gh`, `git` and `jq` | with [Homebrew](https://brew.sh) if you have it. Otherwise in `~/.local/bin`: herdr with its own installer, and `gh` and `jq` as released on GitHub, checked against the checksums there |
| co-herdr, its latest release | `~/.local/share/co-herdr`, linked into `~/.local/bin`, `~/.claude` and `~/.config/heel`: see [what the installer puts where](how-it-works.md#whats-in-the-repo) |
| herdr's hook, so that the report can show what a lead asks you | Claude Code's settings, `~/.claude/settings.json` |
| the plugin in herdr, so that coordinators [come back by themselves](commands.md#after-a-restart) after a restart | herdr's own list: `herdr plugin list` |
| a key in herdr that opens the coordinator, only if you say yes to that too | `~/.config/herdr/config.toml` |
| herdr's welcome screen off, if you have never opened herdr | `~/.config/herdr/config.toml` |
| `~/.local/bin` on your `PATH` | a line in the file of your shell, such as `~/.zshrc` |

- **What you have stays as it is.** It upgrades nothing, though Homebrew may update itself and what the new tools need. An
  install of co-herdr that is there already stays where it is, at its version. To update it: [`coh update`](commands.md#updating). As a plugin, it asks whether to update
  one that is at an older release.
- **It never uses sudo.** On a Mac without Homebrew, `git` comes with Apple's own installer, which asks you in a window. On Linux
  only your system can install `git`: then it stops, and says the command.
- **If something fails or you stop it,** run the same command again. It goes on from there.
- **It reports nothing to anyone.** It only asks for the downloads, and turns off the usage reports of Homebrew, `gh` and Claude
  Code for as long as it runs.

After `bash` in the second way, add `-s -- --dry-run` to only see the list, or `-s -- --yes` where nobody can answer, such as in CI.

Then start the coordinator, with the path of your project:

```bash
coh init ~/code/website
```

Until you open a new terminal window, that may have to be `~/.local/bin/coh init ~/code/website`.

## By hand

The same without the script. Skip what you have.

**1. Get the tools.** Install [Claude Code](https://claude.com/claude-code), and with Homebrew:

```bash
brew install herdr gh git jq
```

On Linux without Homebrew, get herdr with `curl -fsSL https://herdr.dev/install.sh | sh`, and the others from your package
manager.

This herdr is [the terminal version](https://herdr.dev/tui/), and co-herdr is tested with its version 0.9.5. The Herdr desktop app is
a different program, and co-herdr isn't made for it.

**2. Put `~/.local/bin` on your `PATH`,** where `coh` goes, and herdr's own installer puts herdr. Skip this if
`echo $PATH` shows it already. Else run this, and open a new terminal window:

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
```

With bash, use `~/.bashrc` on Linux and `~/.bash_profile` on a Mac.

**3. Get co-herdr,** and add herdr's hook to Claude Code:

```bash
git clone https://github.com/eozsahin1993/herdr-heel ~/.local/share/co-herdr
~/.local/share/co-herdr/install.sh
herdr integration install claude
herdr plugin link ~/.local/share/co-herdr
```

The clone can be anywhere: `coh update` finds it. `install.sh --dry-run` shows what it would link, and where.

The last line makes it herdr's plugin, from that folder. `coh key --write` adds the key.

**4. Start the coordinator,** as above. The first time you open herdr, press Enter at its welcome, then Esc.
