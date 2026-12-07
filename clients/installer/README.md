# ownwing

OwnWing, your agentic private cloud: Photos, Files, Notes, Calendar, Reminders and Contacts, one
sign-in, native apps, and the apps your family describes, on your own machine, set up by the coding
agent you already use. Free and open source (MIT): https://github.com/ownwing-app/ownwing

```bash
npx ownwing install
```

It puts OwnWing in `~/ownwing`, makes its skills ready for your agent (Claude Code, Codex, Cursor
CLI, Gemini CLI, OpenCode, GitHub Copilot CLI) and starts it on `/ownwing init`, which reads the
machine, asks a few questions (who uses it, which drive, which apps), then builds and starts
everything.

```bash
npx ownwing update      # back up, then update the code and restart the stack
npx ownwing help        # --dir, --agent, --no-launch, --yes, --ref
```

```bash
npx ownwing mcp --login   # a stdio MCP server for your agent: signs in to OwnWing, forwards to mcp.<domain>
```

`mcp` lets your own agents (Claude Code, Codex and others) search and act inside your apps, with the
read or read-and-write access you grant app by app (`docs/mcp.md`).

Needs Node 18+, `git`, and Linux or macOS (Windows: WSL). Docker too: the setup helps install it.
Documentation: `docs/coding-agents.md` in the repository. License: MIT.
