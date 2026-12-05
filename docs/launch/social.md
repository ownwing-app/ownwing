# OwnWing launch: every post, ready to paste

The launch week's posts in one place: Product Hunt's own text is in `docs/launch/product-hunt.md`,
the background research and the longer plan in `docs/launch/promotion.md`. Updated 2026-12-05 for
v0.1.1, the introduction video, the Store and Discord.

## 0. Read this first

- **One hook everywhere: "the app your home is missing"** (section 1). Every post ends by asking
  for it, so people have a reason to reply, and replies are what X and LinkedIn reward most.
- **Never ask for votes** (Product Hunt, Hacker News and Reddit all remove you for it). Ask people
  to try it, reply, or tell you what they'd need.
- **Hacker News and Reddit text must be yours.** HN's guidelines now forbid generated or AI-edited
  text, and both crowds spot it. For those, this file gives the facts and the shape; write the words
  yourself. X, LinkedIn, Bluesky and Discord drafts below are ready to paste, but read them aloud
  once and change anything that doesn't sound like you.
- **Say how you used agents**, plainly: much of the code was written with coding agents (mostly
  Claude Code) under your direction; you designed it, reviewed and tested it, and run it for your
  family. r/selfhosted asks for this; HN readers ask anyway.
- **Links go in the first reply or comment** on X and LinkedIn, not in the post.
- **What's true today**: web apps in any browser; Android APK on GitHub releases (v0.1.1); iPhone:
  build with Xcode and a free Apple ID, TestFlight and the App Store coming soon; Mac and Windows
  from source. `npx ownwing install` (npm 0.1.1). The Store has one app (Links) so far.
- **The video**: the full introduction video (2:35) is on the site and on YouTube
  (https://youtu.be/M4RVYS5DN8o, public since 2026-12-05). X takes 2:20 at most without
  Premium: upload `local/film/renders/ownwing-intro-x-2m20.mp4` there. LinkedIn takes the full one
  (`local/film/renders/ownwing-launch-v4-60fps.mp4`) or the square cut (`…-v4-1x1.mp4`).
- Replace `<PH_LINK>` with the live Product Hunt URL on Monday.

## 1. The hook: the app your home is missing

Ask everyone, on every platform: **"What's the one small app your home is missing?"** Then build
some of them, in public:

- **Each evening Tuesday to Friday**, pick one reply (the most liked, or the one you like best),
  have your coding agent build it as an OwnWing extension, and record it unedited (a screen
  recording, sped up where it's slow). Post the clip as a quote of the person who asked, with
  their name on the app.
- **Publish each one to the Store** (`./ownwing ext publish`), so anyone can add it with
  `./ownwing ext add <id>`.
- **Discord is where it lives**: ideas in `#💡・app-ideas`, the builds in `#🪄・agent-built-apps`,
  the finished apps in `#🏪・store`.
- **Then hand it over**: from the next Monday, a two-week "first extension" challenge in Discord
  for anyone's agent (section 7): the best ones go in the Store with a shout-out.

Keep promises small: "I'll build a few of them this week", never "all of them".

## 2. X

One native thread, the video on the first post, links in the first reply. Answer every reply by
hand in the first hours: a reply X counts many times a like, and a reply between people who
follow each other counts more.

**Post 1 (video attached: the 2:20 cut)**

```
For a while I've run a home server and could never find the apps I wanted. Each idea took a weekend; the plumbing (sign-in, backups, HTTPS, a phone app) took a month.

So I built that layer once. OwnWing, your agentic private cloud: free and open source.
```

**Reply 1 (links)**

```
Product Hunt: <PH_LINK>
Code (MIT): https://github.com/ownwing-app/ownwing
Site: https://ownwing.app
```

**Post 2**

```
Your coding agent sets it up: `npx ownwing install`, and Claude Code, Codex or Cursor checks the machine, asks a few questions, shows a plan and builds it.

Out of the box: Photos, Files, Calendar, Reminders, Contacts and Notes, as plain files on your own disk.
```

**Post 3**

```
The agentic part: describe an app ("a chores board for the kids") and your agent builds it as an OwnWing app, with sign-in, storage and native screens on the web, iPhone and Android already there.

Your AI agents can use all of it too, over MCP, with the access you choose.
```

**Post 4 (the hook)**

```
So, a question, and an offer:

What's the one small app your home is missing?

Reply with it. Every evening this week I'll pick one, have my agent build it live, and put it in the OwnWing Store with your name on it.
```

**Post 5**

```
Today: the web apps, and the Android app on GitHub. iPhone: build it with Xcode for now (TestFlight and the App Store soon); Mac and Windows from source.

Come build with us on Discord: https://discord.gg/jek3qUzUzv
```

**Each evening (quote-post the person whose idea it is)**

```
Built @<name>'s idea tonight: <the app>, in <minutes> minutes, with my coding agent and OwnWing.

Unedited recording below. It's in the Store now: ./ownwing ext add <id>

Tomorrow's pick comes from the replies. What's yours?
```

## 3. LinkedIn

A document post (carousel) does best there now. Upload `docs/launch/linkedin-carousel.pdf`
(7 slides) with this text, then the links in the first comment. Post it Monday morning and keep
the next hour free to answer comments.

```
I'm a PhD student at Mila and Polytechnique Montréal, and for a while I've run a small server at home.

I never found the apps I wanted, so I kept building my own: a photo library, a drive, a finance tracker. Each idea took a weekend. The plumbing took a month: sign-in, users, backups, HTTPS, sync, a phone app. Every single time.

So I built that layer once. Today I'm sharing it: OwnWing, your agentic private cloud. Free and open source (MIT).

- Six apps a family uses every day: Photos, Files, Calendar, Reminders, Contacts, Notes, on hardware you own
- One sign-in for all of them, with Face ID or a fingerprint
- Native apps for iPhone, Android, Mac and Windows
- A coding agent that sets it up, and then builds the apps your family describes, with no phone app to write

The part I care most about: describe the app you're missing and your agent builds it, signed in and on every device. So here's an offer for this week.

What's the one small app your home is missing? Tell me in the comments. Every evening I'll build one of them live with my agent and publish it for everyone, with your name on it.

Links in the first comment.
```

**First comment**

```
Code (MIT): https://github.com/ownwing-app/ownwing
Site and the 2-minute introduction video: https://ownwing.app
Product Hunt: <PH_LINK>
Discord, if you'd like to build with us: https://discord.gg/jek3qUzUzv
```

## 4. Hacker News (Show HN)

**Write the post and every comment yourself.** HN forbids generated or AI-edited text, and
reportedly limits Show HN for new or low-karma accounts since March 2026: check your account can
post before Tuesday. The link is the repository, not the site.

- **Title:** `Show HN: OwnWing – a self-hosted private cloud that your coding agent sets up`
- **URL:** https://github.com/ownwing-app/ownwing
- **When:** Tuesday 08:30 ET (10:30 on this laptop's clock, UTC−3), the day after Product Hunt, so
  you can stay in the thread for three hours. (One 2026 study found Monday 00:00 UTC, that is
  Sunday 19:00 ET, the best slot; it would land in Product Hunt's eve, so only if you have the energy.)
- **Your first comment, in your words, covering:**
  1. Who you are and the itch: the plumbing you rebuilt for every app.
  2. What it is: one Docker Compose stack; the six apps; plain files and open formats (.ics, .vcf,
     CalDAV, CardDAV, WebDAV); one OIDC sign-in with passkeys; native apps, no web views.
  3. The two odd parts: the coding agent installs it (plan first, waits for your go, never asks for
     passwords or sudo, never deletes); extensions describe their screens as data that every client
     draws natively. And the MCP gateway with per-app grants.
  4. How you used agents to build it, and what you decided yourself.
  5. What works today and what doesn't (iPhone build-yourself, no off-site backup, no email).
  6. How to try it: `npx ownwing install`, or by hand, then `./ownwing demo` for made-up data.
  7. The feedback you want: the screens-as-data design, and installs on setups unlike yours.
- **Don't** link the Product Hunt page, ask anyone to upvote, or repost if it sinks.

## 5. Reddit

Same rule as HN: your own words, the facts below. One sub at a time, a day apart; stay two hours
after each post; read the sidebar first (I couldn't fetch any of them).

- **r/selfhosted (Wednesday):** projects under three months old go in the weekly **"New Project"
  megathread**, as a comment (a standalone post gets removed). Use its template, and say how AI was
  used. Lead with what's in the stack, how data stays plain files, and the hardware it needs (Docker
  Compose 2.24+, about 10 GB of disk; Photos and its models want the most memory; nothing open to
  the internet, a tailnet for away from home).
- **r/homelab (Thursday):** read its 2026 "New Rules & Processes on Software Projects" first. If a
  post is allowed: the "Project: Software" flair, the hardware first, one screenshot of
  `./ownwing status`, a photo of your own box if you have one.
- **r/SideProject (Thursday or Friday):** the maker's story, the build-it-live offer, the video.
- **r/ClaudeAI (Friday), only if its rules allow project posts:** the angle is "how I let Claude
  Code install and extend a home server": the `/ownwing` skill, its guardrails, the MCP gateway.
- **Skip r/opensource** (it bans AI-built projects and wants a year of history) and r/LocalLLaMA.

## 6. Bluesky and Mastodon

Short, personal, the video attached; Mastodon (fosstodon.org) prefers less promotion, so lead with
the open-source part.

```
For a while I've run a home server and rebuilt the same plumbing for every app: sign-in, backups, HTTPS, a phone app.

So I built it once and opened it up: OwnWing, a self-hosted private cloud your coding agent sets up. MIT.

What small app is your home missing?

https://github.com/ownwing-app/ownwing
```

Tags for Mastodon: `#selfhosted #homelab #opensource #foss`.

## 7. Discord

**`#📢・announcements`, Monday 07:30 ET**

```
We're live 🎉 OwnWing v0.1.1 is out: the code, the Android app and the docs are all public.

👉 Product Hunt: <PH_LINK> (comments and questions welcome there)
🎬 The introduction video: https://ownwing.app

This week: drop the small app your home is missing in #💡・app-ideas. Every evening I'll build one with my agent, live, and publish it to the Store with your name on it.
```

**`#🪄・agent-built-apps`, the next Monday: the first-extension challenge**

```
🧩 Two weeks, one challenge: build your first OwnWing extension with your coding agent.

How: `./ownwing ext new <name>`, describe the app to your agent, and share a screenshot or a short clip here before Sunday the 27th.
Categories: 🏡 family · 🧒 kids · 🔧 home · 🤪 weirdest.
The favourites go in the Store with a shout-out, and we'll demo them together on a Discord stage.
```

## 8. Newsletters and creators

**selfh.st (Monday, https://selfh.st/submit/):** the project section, not an ad. It tags projects
"AI-assisted", so say so.

```
OwnWing (https://github.com/ownwing-app/ownwing), MIT. A self-hosted private cloud: Photos, Files, Notes, Calendar, Reminders and Contacts with native iPhone and Android apps, Mac and Windows file sync, and one OIDC sign-in, that your coding agent installs and extends. New apps are extensions whose screens are data drawn natively on every device; an MCP gateway lets your own agents use the apps. AI-assisted: much of the code was written with coding agents under my direction. First release v0.1.1 (2026-12-07). Video: https://youtu.be/M4RVYS5DN8o
```

**Self-hosting YouTubers (Tuesday, one short email each, by hand):** for example DBTech, Christian
Lempa, Techno Tim, Jim's Garage, and Servers@Home's monthly roundup of new self-hosted apps.

```
Subject: A new self-hosted private cloud your coding agent sets up

Hi <name>, I'm <your name>, a PhD student in Montréal. I've just open-sourced OwnWing (MIT): Photos, Files, Calendar, Reminders, Contacts and Notes in one Docker Compose stack with native phone apps, set up by a coding agent (`npx ownwing install`), which can then build small apps for the family. 2-minute video: https://youtu.be/M4RVYS5DN8o. Code: https://github.com/ownwing-app/ownwing. If it fits your channel, I'd be glad to answer anything or walk you through it.
```

## 9. Other places, most useful first

| Where | What to do | When |
|---|---|---|
| selfh.st | Submit (section 8) | Monday |
| Self-hosting YouTubers | One email each (section 8) | Tuesday |
| Bluesky, fosstodon | The short post (section 6) | Monday |
| dev.to | Your own write-up of how it's built (the draft in `promotion.md` 4.3, rewritten in your words) | Wednesday |
| DevHunt, Peerlist, Uneed | List it; small but free | Any day this week |
| The official MCP registry | List the gateway (`server.json`, `mcp-publisher`); needs an `mcpName` in the npm package, so the next installer version | After Tuesday |
| awesome-mcp-servers | A pull request | After Tuesday |
| awesome-selfhosted | Not yet: it needs a first release 4 months old (about April 2027) | Later |
| Lobsters | Not yet: invitation only, and a 70-day wait to post your own work | Later |

## 10. Schedule

Times in Eastern (Montréal), with this laptop's clock (UTC−3) in brackets.

| When | What |
|---|---|
| Sun evening | Seed Discord with people you know. Check your HN account can post. Sleep. |
| Mon 03:01 (05:01) | Product Hunt goes live by itself; the first comment posts with it. |
| Mon 07:30 (09:30) | Discord announcement (section 7). |
| Mon 08:00 (10:00) | X thread (section 2). Stay on the replies. |
| Mon 08:30 (10:30) | LinkedIn carousel (section 3). Keep the next hour for comments. |
| Mon 09:00 (11:00) | selfh.st; Bluesky and fosstodon. |
| Mon all day | Answer every comment within the hour; an issue per bug; watch `npx ownwing install` reports. |
| Mon evening | First "app your home is missing" build, posted as a quote. |
| Tue 08:30 (10:30) | Show HN (section 4), then three hours in the thread. Emails to YouTubers. |
| Tue to Fri evenings | One build a night from the replies (section 1). |
| Wed 09:00 (11:00) | r/selfhosted megathread comment; dev.to post. |
| Thu 09:00 (11:00) | r/homelab if allowed; r/SideProject. |
| Fri | r/ClaudeAI if allowed; a thank-you post on X and LinkedIn with what you learned. |
| Next Mon | The first-extension challenge in Discord (section 7). |

## 11. Reply bank

Short, honest, grounded in the docs. Edit each one to the person; on HN and Reddit, use them as
notes and answer in your own words.

**Why not Nextcloud?**
It's a fair question, and Nextcloud is a great project. I wanted something shaped differently:
native iPhone, Android, Mac and Windows apps (no web views) over one contract, one sign-in with
Face ID or a fingerprint, files that stay plain folders, and an install your coding agent does for
you. If Nextcloud already works for your household, keep it.

**What about backups?**
`./ownwing backup` saves the apps' state (people, passkeys, databases, secrets, certificates) into a
private folder. People's files live in a normal folder, so you back them up with whatever you trust
for big folders (snapshots, restic, borg, rsync). Off-site copies aren't built in for this launch;
the docs say to copy backups to another machine or drive and test a restore.

**Is it secure?**
Everything signs in through one place, OwnWing ID (passkeys, passcode, two-step codes, step-up for
sensitive actions), and nothing is opened to the internet by default. It's still new software that
guards family data, so please read `SECURITY.md`: report problems privately through GitHub's
private vulnerability reporting, and I answer within a week.

**What hardware does it need?**
A Linux server, a NAS that runs Docker, or a laptop (Linux, or a Mac with Docker Desktop), about
10 GB of free disk plus room for your files. Photos and its models are the hungry part (up to 6 GB
and 10 GB by default, both settings); without Photos a couple of gigabytes is plenty.
`./ownwing doctor` checks the machine.

**What can my AI agent do with it?**
Whatever you grant it, as you: when it connects to the MCP gateway you choose, app by app, read or
read and write, and it can then search and act inside those apps (`docs/mcp.md`). It goes through
the same apps, rules and audit as the web and the phones; it never touches the data on disk.

**Does it do email?**
Not in this launch. Today it's photos, files, calendar, reminders, contacts and notes. Email is
something people ask about, so tell me how you'd use it.

**Why MIT?**
So anyone can use it, change it and build on it, at home or in a product, with no strings: the
more people make apps for it, the better it gets for everyone. It comes with no warranty.

**Does it phone home?**
There's no account with me and no analytics I've added to the apps; they talk to your server. The
apps don't update themselves yet (you download a new release), and each release lists SHA-256
checksums. It's all open source, so you can read it.

**What can the coding agent change?**
It reads your machine, asks questions with recommended answers, shows a plan and waits for your
go before it builds and starts anything. Afterwards it can add an app, invite someone, build the
iPhone app, fix what's down, back up and update. You type your own passwords and sudo lines; it
never asks for them, never formats or mounts a drive, and never deletes files.
