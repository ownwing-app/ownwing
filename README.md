<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/ownwing-logo-dark.svg">
    <img src="docs/brand/ownwing-logo.svg" width="240" alt="OwnWing">
  </picture>
</p>

<h3 align="center">Your agentic private cloud</h3>

<p align="center">
  Photos, files, calendar, reminders, contacts and notes on your own server.<br>
  Your coding agent sets it up and builds the apps your family needs. Your AI agents use it.
</p>

<p align="center">
  <a href="https://ownwing.app">Website</a> ·
  <a href="docs/coding-agents.md">Get started</a> ·
  <a href="https://discord.gg/jek3qUzUzv">Discord</a> ·
  <a href="https://youtu.be/M4RVYS5DN8o">Watch the introduction video</a> ·
  <a href="https://github.com/ownwing-app/ownwing/releases/latest">Downloads</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-2f6fed"></a>
  <a href="https://github.com/ownwing-app/ownwing/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ownwing-app/ownwing?color=2f6fed"></a>
  <a href="https://discord.gg/jek3qUzUzv"><img alt="Discord" src="https://img.shields.io/badge/chat-Discord-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <img src="docs/launch/gallery/1-family.png" alt="OwnWing on a laptop, an iPhone and an Android phone" width="820">
</p>

> [!WARNING]
> **OwnWing is an ongoing project.** It is young and changes quickly: expect rough edges, and keep
> a backup of anything you put in it. **Don't expose its apps to the internet yet**: run it on your
> home network, and reach it from away through a [tailnet](docs/tailnet.md), never through an open
> port or a public domain pointing at it.

## Why OwnWing

I've had a home server for some time, and I could never find the apps I actually wanted. So I kept
building my own, and every new one meant redoing the same plumbing: sign-in, users, backups, HTTPS,
sync, a phone app. The idea took a weekend; the plumbing took a month.

So I built the thing underneath. **OwnWing does the plumbing once**, so you (and your coding agent)
only build the app. It started as my family's setup; it's open source now so we can all make useful
little apps for our homes instead of fighting setup.

## What you get

| | |
|---|---|
| 🖼️ **Photos** | A fast library on plain files: timeline, albums, places, search and faces (optional models), phone backup, shared albums, a family library. |
| 📁 **Files** | Your own drive: sharing with people and links, versions, search inside documents, trash with undo. In Finder, File Explorer and the phones' file pickers. |
| 📅 **Calendar** | Many calendars, repeats, invitations, a Family calendar. Bring your Google or Outlook calendars (import or subscribe). Syncs with the phones' own calendar. |
| ✅ **Reminders** | Lists, smart lists, due dates, subtasks, shared lists, reminders for someone at home. Syncs with the phones' own Reminders. |
| 👤 **Contacts** | The family address book, groups, duplicates merged, faces from Photos. Syncs with the phones' own contacts. |
| 📝 **Notes** | Rich notes with checklists, tables and drawings, live editing together, versions, locked notes. Import from Notion, Evernote and Google Keep. |
| 🔑 **Your OwnWing account** | One sign-in for every app and device: passkeys, Face ID, Touch ID, Windows Hello, fingerprints. Invite your family and choose who gets which app. |
| 📱 **Native apps** | iPhone, Mac and Android (no web views; the Mac puts your files in Finder too), plus a Windows app that puts them in Explorer. 54 languages. |

Photos, files, events and contacts stay as plain files on your disk (every photo a file, every event an
`.ics`, every contact a `.vcf`), and Notes exports to Markdown, so you can leave any time. Nothing is opened to the internet, and for now nothing should be: away from home, your devices
reach it over a [tailnet](docs/tailnet.md).

## Get started

With Node 18+ and the coding agent you already use (Claude Code, Codex, Cursor, Gemini CLI, OpenCode,
GitHub Copilot CLI):

```bash
npx ownwing install
```

Your agent runs **`/ownwing init`**: it checks the machine (Docker, drives, memory, ports), asks a few
questions (who uses it, where your files live, which apps), shows you the plan, builds everything and
hands you the link to create your account. 15 to 40 minutes, mostly the first build.

After that, just ask:

```text
/ownwing                 what runs, and what's left to do
/ownwing add photos      another app, or an extension
/ownwing invite          an account for someone at home
/ownwing update          back up, update, check
/ownwing fix             something's down
```

<details>
<summary><strong>Without an agent</strong></summary>

```bash
git clone https://github.com/ownwing-app/ownwing.git && cd ownwing
./ownwing init     # domain, where data and files live, which apps
./ownwing up       # builds, starts, prints the addresses and a one-time setup link
./ownwing demo     # optional: made-up photos, files, events, contacts and notes to look around
```

Needs Docker with Compose 2.24+, `bash` and `git`, about 10 GB of disk, and ports 80/443 (or others).
`./ownwing doctor` checks it all. Full guide: [docs/install.md](docs/install.md).
</details>

## Build the apps your family needs

The core apps are a start. Describe what's missing, and your coding agent builds it as an OwnWing
**extension**:

> *"A recipes app for our family."* · *"A chores board for the kids."* · *"A tracker for our car's maintenance."*

Sign-in, roles, storage and backups are already there, and the screens are described as data, so the
new app shows up natively on the web, the iPhone and Android without writing a phone app.

```bash
./ownwing ext new recipes        # starts from Pomodoro, the example extension
./ownwing ext add <git url>      # someone else's extension
```

Guide: [docs/extensions.md](docs/extensions.md).

## Let your AI agents use it

OwnWing has an **MCP gateway**: connect Claude Code (or any MCP client), sign in with OwnWing, and
choose app by app what the agent may read or change. Then ask about your photos, files, calendar and
notes from the agent, through the same rules and audit log as the apps.

```bash
claude mcp add --transport http ownwing https://mcp.<your domain>/mcp
```

Guide: [docs/mcp.md](docs/mcp.md).

## On your devices

| | Today | Coming soon |
|---|---|---|
| 🌐 **Web** | Every app, in any browser | |
| 🤖 **Android** | The APK on [GitHub releases](https://github.com/ownwing-app/ownwing/releases/latest) | F-Droid |
| 🍎 **iPhone** | Build it yourself with Xcode and a free Apple ID ([guide](docs/iphone.md)) | TestFlight and the App Store |
| 💻 **Mac** | Build from source ([guide](docs/mac.md)) | A signed download |
| 🪟 **Windows** | Build from source ([guide](docs/windows.md)) | A signed installer |

Thunderbird, DAVx5 and other CalDAV/CardDAV/WebDAV clients work too, with an app password
([docs/sync-clients.md](docs/sync-clients.md)).

## Documentation

**Start:** [Set up with a coding agent](docs/coding-agents.md) · [Install by hand](docs/install.md) ·
[Configuration](docs/configuration.md) · [Backup and restore](docs/backup.md) · [Away from home](docs/tailnet.md) ·
[Troubleshooting](docs/troubleshooting.md)

**Apps:** [Calendar](docs/calendar.md) · [Reminders](docs/reminders.md) · [Contacts](docs/contacts.md) ·
[Notes](docs/notes.md) · [Sync clients](docs/sync-clients.md)

**Devices:** [iPhone](docs/iphone.md) · [Android](docs/android.md) · [Mac](docs/mac.md) · [Windows](docs/windows.md)

**Build:** [Extensions](docs/extensions.md) · [MCP gateway](docs/mcp.md) · [Releasing](docs/releasing.md) ·
[Privacy](docs/privacy.md)

All of it is also on [ownwing.app/docs](https://ownwing.app/docs/coding-agents/).

## Repository layout

```
apps/         the servers: auth (the sign-in), photos, files, notes, calendar, contacts, mcp
clients/      ios, android, desktop (Mac and Windows), installer (npx ownwing)
packages/     contracts (what each server answers), sdk (for extensions), crates (shared Rust)
extensions/   apps that plug in: pomodoro (the example), and yours
docs/         these docs, site/ (ownwing.app), brand/, launch/
tools/        scripts (checks, releases), i18n (54 languages), templates, agent (maps for coding agents)
```

`ownwing` (the CLI), `compose.yaml`, `Caddyfile` and `.env.example` sit at the root.

## Community

- **Chat:** [Discord](https://discord.gg/jek3qUzUzv): help, ideas for apps, and what people build
- **Contribute:** read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md)
- **Security:** report privately, as [SECURITY.md](SECURITY.md) explains

## License

OwnWing is free and open source under the [MIT License](LICENSE): use it, change it, build on it,
ship what you make with it. Copyright (c) 2026 OwnWing contributors.

Third-party parts keep their own licences. In particular, Photos' optional face-recognition model
(InsightFace) is for non-commercial use only; see [apps/photos/docs/operations.md](apps/photos/docs/operations.md).
