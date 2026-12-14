# Installing Atonacht for an AI agent

These instructions are for an AI coding agent (Claude Code, Codex or another)
that a user asked to "install the Atonacht skill and CLI". Follow the steps in
order and use the section for the agent you are. Ask the user before changing
their shell profile.

Atonacht is a local-first notes app. Its documents are files on the user's
computer, and the `atonacht-cli` command reads and writes them. The `atonacht-cli-md` skill
teaches you to use that command. Install both: the skill does nothing without
the command.

## 1. Find or install the `atonacht-cli` command

Check first:

```sh
atonacht-cli --version
```

If it prints `atonacht-cli <version>`, go to step 2. Otherwise the command ships
inside the Atonacht app:

- **macOS:** the app is at `/Applications/Atonacht.app`. Ask the user to open
  Atonacht and click **Settings › Agent › Install Command**
  (设置 › Agent › 安装命令行工具; called Agent Connector / 连接 Agent in 0.2.0), or link it yourself (no administrator password needed):

  ```sh
  mkdir -p ~/.local/bin
  ln -sf /Applications/Atonacht.app/Contents/MacOS/atonacht-cli ~/.local/bin/atonacht-cli
  ```

  If `~/.local/bin` is not on `PATH`, ask the user before adding
  `export PATH="$HOME/.local/bin:$PATH"` to `~/.zprofile` (or their shell's
  profile), and use `~/.local/bin/atonacht-cli` in the meantime.
- **Windows:** the installer puts `atonacht-cli` on the user's `PATH`; open a new
  terminal. It is also at `%LOCALAPPDATA%\Programs\atonacht-cli.md\atonacht-cli.exe`.
- **Linux:** `atonacht-cli` is in the package's `bin/` folder, beside `atonacht`.
  Link it into a folder on `PATH`, e.g. `ln -sf <package>/bin/atonacht-cli ~/.local/bin/atonacht-cli`.

If Atonacht is not installed, its app has no `atonacht-cli` inside, or `atonacht-cli
--version` is (versions without 连接 Agent / Agent Connector in
Settings, which also lack commands the skill uses), tell the user to update to
the latest Atonacht from https://github.com/pham-noah/atonacht-revival and open it once, then continue.

## 2. Install the skill

The skill lives in this repository at `skills/atonacht-cli-md/`. Install it with the
[skills](https://github.com/vercel-labs/skills) CLI (needs Node.js 22.20 or
later). The flags below install for the user (`-g`) without questions (`-y`);
without `-y` it stops to ask, and without `-g` it installs into the current
folder only. Cloning the repository takes up to a minute or two.

### Claude Code

```sh
npx skills add pham-noah/atonacht-revival-cli-md -g -a claude-code -y
```

This puts the skill in `~/.claude/skills/atonacht-cli-md/`.

### Codex

```sh
npx skills add pham-noah/atonacht-revival-cli-md -g -a codex -y
```

This puts the skill in `~/.agents/skills/atonacht-cli-md/`. (Codex's own skill
installer, putting it in `~/.codex/skills/atonacht-cli-md/`, works too, but
`npx skills update` then leaves it out.)

### Other agents

```sh
npx skills add pham-noah/atonacht-revival-cli-md -g -y
```

Add `-a <agent>` for your agent if the skills CLI knows it
(`npx skills add --help` lists them). Without Node.js, copy the folder
`skills/atonacht-cli-md/` from this repository into your agent's skills folder.

## 3. Check

```sh
atonacht-cli --version
atonacht-cli ls
```

`atonacht-cli ls` lists the folders Atonacht has open. If it says there are none,
the user can name the folder their notes are in and `atonacht-cli folders add PATH`
puts it in Atonacht's sidebar. Then tell the user it is installed, and that a
new session picks up the skill.
