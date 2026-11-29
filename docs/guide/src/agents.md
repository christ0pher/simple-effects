# Working with an agent

The editor can be driven from a command line while you work in its windows. That is how a
coding agent takes part in making an effect: it reads the parameters, changes them, takes
screenshots and sees what you change, and you watch the result in the 3D view.

## The control server and `ctl`

Started with `--control ADDR`, the editor listens for requests on that address: one line of
JSON in, one line of JSON out. The command line for it is the editor's own subcommand,
`simple_effects_editor ctl`. It is not an MCP server; an agent calls it like any other
program.

In a checkout, start the editor in one terminal. Give it a folder of your own, so that
nothing in this chapter saves into the library's presets:

```sh
mkdir -p my_effects
just editor-ctl 127.0.0.1:7878 --effects-dir my_effects
```

`just editor-ctl` is `cargo run -p simple_effects_editor -- --control` followed by the
address and the flags you give. It keeps its terminal for as long as the editor runs. In a
second terminal:

```sh
export SFX_CONTROL=127.0.0.1:7878       # the address for every ctl command in this shell
sfx() { target/debug/simple_effects_editor ctl "$@"; }
sfx list                                # "dir" in the reply: the folder that saves go to
```

The second line defines `sfx` as a short name for the command line; the rest of this
chapter uses it. The address is known here because it was given. With port 0
(`--control 127.0.0.1:0`) the editor picks a free port and prints the address as the first
line on its standard output, `{"event":"listening","addr":"127.0.0.1:PORT"}`. Cargo and Bevy
write their own lines to standard error around it, so search the output for `"listening"`
and do not rely on it being the first line you see.

Every reply is one line of JSON. A success has `"ok":true`; an error has `"ok":false` and a
message, and the command exits with a failure status. A request that is refused changes
nothing.

## The guide in the binary

Two commands need no running editor:

```sh
sfx guide                               # the agents' guide, as the binary was built with it
sfx --help                              # every command on one screen
```

`sfx guide` prints the whole command reference, written for agents. Point your agent at it
first. In the repository the same text is
[`crates/simple_effects_editor/AGENTS.md`](https://github.com/christ0pher/simple-effects/blob/main/crates/simple_effects_editor/AGENTS.md).

## A short session

The editor shows the built-in `thruster_flame` first. A built-in effect has no file in the
folder, so the session ends by saving its tuned flame as a new effect there.

```sh
sfx status                              # the shown effect, its inputs, each emitter's cost
sfx quick                               # the simple controls with their ranges: start here
sfx set control.length=1.8              # a named control (thruster_flame's plume length)
sfx set quick.brightness=1.5            # a modifier of the whole effect
sfx get control.length quick.brightness
sfx screenshot /tmp/flame.png --viewport   # the next frame, without the editor's windows
sfx undo                                # the agent's edits are undo steps like yours
sfx save_as my_flame                    # a new effect, in my_effects/my_flame.effect.ron
```

Three things make this safe to do while you are in the windows:

- A request goes through the same path as a click in the windows. What the agent changes
  shows in the windows, and its edits are undo steps like yours.
- Every change is tagged with its source. `sfx watch --source user` prints one line for each
  thing you change, so an agent can build on your edits and need not overwrite them.
- A `set` of several values is all or none.

Agents may also edit an effect's file directly; the editor reloads it as it does for any
outside edit.

## An installed editor

The editor installs as a binary, from crates.io or from the repository:

```sh
cargo install --locked simple_effects_editor
cargo install --locked --git https://github.com/christ0pher/simple-effects simple_effects_editor
```

Start it in your project, with a port you choose so that the address is known:

```sh
cd my_game
simple_effects_editor --scene pbr --control 127.0.0.1:7878 &
export SFX_CONTROL=127.0.0.1:7878
sfx() { simple_effects_editor ctl "$@"; }
sfx list                                # "dir": the folder it opened, or null for none
```

Which folder the editor opens without `--effects-dir` is in
[Making an effect in the editor](editor.md): started in a project, it is the project's
`assets/effects` when there is one. Check `dir` before the first save, and name the folders
yourself when they are elsewhere: `--effects-dir` for the effect files, `--export-dir` for
exports and backups.

## The `effect-live-session` skill

The repository carries a skill, a page of instructions for an agent, for making or tuning an
effect live with a person:
[`.claude/skills/effect-live-session/SKILL.md`](https://github.com/christ0pher/simple-effects/blob/main/.claude/skills/effect-live-session/SKILL.md).
It is plain Markdown and any agent can follow it. Its order of work is worth knowing as a
person too:

1. Start the editor in a window with its control server.
2. Start from a copy (`sfx save_as`), never from a shipped preset in place.
3. Look before and after every change: `sfx status`, a screenshot.
4. Change the simple controls first, then emitters, then keys.
5. Keep a change only when the person says so (`sfx save`).
6. Make the file worth committing: its own texts, provenance and controls.

## Read on

- `sfx guide`, or
  [AGENTS.md](https://github.com/christ0pher/simple-effects/blob/main/crates/simple_effects_editor/AGENTS.md),
  for every command with examples.
- The editor's
  [README](https://github.com/christ0pher/simple-effects/blob/main/crates/simple_effects_editor/README.md#control-cli)
  has the request and reply of each command, for a client that speaks JSON itself.
- [Performance](performance.md): `sfx status` reports each emitter's cost.
