# pi-cord

[![CI](https://github.com/MiroSwisher/pi-cord/actions/workflows/ci.yml/badge.svg)](https://github.com/MiroSwisher/pi-cord/actions/workflows/ci.yml)

`pi-cord` connects Discord to a local [Pi](https://pi.dev) coding agent.

Run one bot per machine, then DM that bot from Discord when you want the Pi agent on that machine to do something.

## Status

Early prototype extracted from a Minecraft server bot. APIs/config may change.

## Features

- DM the bot to control the local Pi agent
- Mention the bot in a Discord server channel
- Owner-only execution by default
- Optional trusted users
- Optional approval flow for untrusted users
- Per-user Pi sessions with `pi --session-id`
- Configurable Pi working directory
- Configurable machine context/prompt
- Configurable per-request timeout that stops a hung Pi run
- Configurable concurrency cap on simultaneous Pi runs

## Safety defaults

By default:

- owner requests run immediately
- trusted users run immediately if configured
- untrusted users are rejected
- approval flow is disabled unless explicitly enabled

## Discord setup

In the Discord Developer Portal:

1. Create an application
2. Add a bot
3. Copy the bot token
4. Enable **Message Content Intent**
5. Invite the bot with permissions:
   - View Channels
   - Send Messages
   - Read Message History
   - Add Reactions

## Configuration

Copy:

```bash
cp config.example.toml config.toml
```

Set your Discord token in the environment:

```bash
export DISCORD_TOKEN="your-token"
```

Edit `config.toml`:

```toml
[discord]
token_env = "DISCORD_TOKEN"
owner_id = 123456789012345678
trusted_users = []
allow_dm_commands = true
allow_server_mentions = true

[approval]
enabled = false

[pi]
bin = "pi"
working_dir = "/home/me/project-or-server"
session_prefix = "pi-cord"
timeout_secs = 300
max_concurrent = 2
context = """
This Pi agent runs on my server.
Keep responses concise and do not reveal secrets.
"""
```

`timeout_secs` stops a Pi run that exceeds the limit (0 disables it).
`max_concurrent` caps how many Pi processes run at once; further requests
are told the bot is busy, while owner-approved requests wait for a slot.

Run:

```bash
cargo run -- config.toml
```

Or set:

```bash
export PI_CORD_CONFIG=/path/to/config.toml
cargo run
```

## How requests work

### DM

If you DM the bot, the bot treats the whole message as the request.

### Server channel

If you mention the bot in a server, the bot removes its mention and treats the rest as the request.

### Authorization

- owner: runs immediately
- trusted user: runs immediately
- untrusted user with approval disabled: rejected
- untrusted user with approval enabled: owner gets Approve/Reject buttons in DM

## Pi execution

`pi-cord` runs Pi like this:

```bash
cd <working_dir>
pi --session-id pi-cord-user-<discord-user-id> -p "<prompt>"
```

Each Discord user gets their own stable Pi session ID.

`working_dir` matters because Pi uses it for:

- relative paths
- commands
- context files like `AGENTS.md`
- project-local sessions

## Multiple machines

Recommended v1 approach: create one Discord bot application per machine.

Examples:

- `minecraft-pi`
- `desktop-pi`
- `homelab-pi`

Then DM the specific bot for the machine you want to control.

This avoids needing a central router and keeps each bot token scoped to one machine.

## systemd sketch

```ini
[Unit]
Description=pi-cord
After=network.target

[Service]
Type=simple
WorkingDirectory=/home/me/pi-cord
ExecStart=/home/me/pi-cord/pi-cord /home/me/pi-cord/config.toml
EnvironmentFile=/home/me/pi-cord/.env
Environment="HOME=/home/me"
Restart=always
RestartSec=5

[Install]
WantedBy=multi-user.target
```

`.env` might contain:

```bash
DISCORD_TOKEN=...
```

## Notes

If the service can run `pi` manually but `pi-cord` cannot, set `bin` in `config.toml` to the absolute path from:

```bash
which pi
```

## License

MIT — see [LICENSE](LICENSE).
