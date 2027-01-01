# Installing

You need a Mac or Linux, a project on GitHub, and a Claude plan. There are two ways, and both end in the same install.

**If you have [herdr](https://herdr.dev/tui/)**, in a terminal:

```bash
herdr plugin install eozsahin1993/herdr-heel
```

herdr shows what the plugin runs, and asks. Then go to a pane in your project, and press [the key](commands.md#the-key) that it
offers you, or type `heel open`.

**If you don't**, this gets everything:

```bash
curl -fsSL https://raw.githubusercontent.com/eozsahin1993/herdr-heel/main/get.sh | bash
```

## What it does

Both run the same script, [`get.sh`](../get.sh). It looks at what you have, lists what it's going to do, and asks once. If you say
no, nothing has changed. As a plugin, it only asks if it needs more than Heel itself. Then it does only what is missing:

| What | Where |
|---|---|
| Claude Code | with its own installer |
| herdr, `gh`, `git` and `jq` | with [Homebrew](https://brew.sh) if you have it. Otherwise in `~/.local/bin`: herdr with its own installer, and `gh` and `jq` as released on GitHub, checked against the checksums there |
| Heel, its latest release | `~/.local/share/heel`, linked into `~/.local/bin`, `~/.claude` and `~/.config/heel`: see [what the installer puts where](how-it-works.md#whats-in-the-repo) |
| herdr's hook, so that the report can show what a lead asks you | Claude Code's settings, `~/.claude/settings.json` |
| the plugin in herdr, for the key below, and so that coordinators [come back](commands.md#after-a-restart) complete after a restart | herdr's own list: `herdr plugin list` |
| a key in herdr that opens the coordinator, only if you say yes to that too | `~/.config/herdr/config.toml` |
| herdr's welcome screen off, if you have never opened herdr | `~/.config/herdr/config.toml` |
| `~/.local/bin` on your `PATH` | a line in the file of your shell, such as `~/.zshrc` |

- **What you have stays as it is.** It upgrades nothing, though Homebrew may update itself and what the new tools need. An
  install of Heel that is there already stays where it is, at its version. If a newer one is out, it says so. To update it:
  [`heel update`](commands.md#updating). As a plugin, it asks whether to do that. One that is still called co-herdr is brought to
  0.4.0, in a new folder: see [from before 0.4.0](commands.md#from-before-040).
- **It never uses sudo.** Without Homebrew, `git` comes with Apple's own installer on a Mac, which asks you in a window. On Linux
  only your system can install it then: it stops, and says the command.
- **If something fails or you stop it,** run the same command again. It goes on from there.
- **It reports nothing to anyone.** It only asks for the downloads, and turns off the usage reports of Homebrew, `gh` and Claude
  Code for as long as it runs.

After `bash` in the second way, add `-s -- --dry-run` to only see the list, or `-s -- --yes` where nobody can answer, such as in CI.

Then start the coordinator, with the path of your project:

```bash
heel init ~/code/website
```

Until you open a new terminal window, that may have to be `~/.local/bin/heel init ~/code/website`.

## By hand

The same without the script. Skip what you have.

**1. Get the tools.** Install [Claude Code](https://claude.com/claude-code), and with Homebrew:

```bash
brew install herdr gh git jq
```

On Linux without Homebrew, get herdr with `curl -fsSL https://herdr.dev/install.sh | sh`, and the others from your package
manager.

This herdr is [the terminal version](https://herdr.dev/tui/), and Heel is tested with its version 0.9.5. The Herdr desktop app is
a different program, and Heel isn't made for it.

**2. Put `~/.local/bin` on your `PATH`,** where `heel` goes, and herdr's own installer puts herdr. Skip this if
`echo $PATH` shows it already. Else run this, and open a new terminal window:

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
```

With bash, use `~/.bashrc` on Linux and `~/.bash_profile` on a Mac.

**3. Get Heel,** and add herdr's hook to Claude Code:

```bash
git clone https://github.com/eozsahin1993/herdr-heel ~/.local/share/heel
~/.local/share/heel/install.sh
herdr integration install claude
herdr plugin link ~/.local/share/heel
```

The clone can be anywhere: `heel update` finds it. `install.sh --dry-run` shows what it would link, and where.

The last line makes it herdr's plugin, from that folder. `heel key --write` adds the key.

**4. Start the coordinator,** as above. The first time you open herdr, press Enter at its welcome, then Esc.
