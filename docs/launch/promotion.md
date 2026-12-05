# OwnWing promotion kit (launch Monday 2026-12-07, 00:01 PT = 03:01 ET)

Written 2026-12-04. Nothing here has been posted. Items marked **[VERIFY]** rest on second-hand sources
(Reddit blocked automated fetching, so every subreddit rule below must be re-read on the live sidebar
before posting). Items marked **[OWNER]** need a fact only the maker knows. No numbers about OwnWing are
invented; numbers about other projects are quoted from the cited source and are self-reported unless noted.

## 0. State of the repo's own launch files

- Done (2026-12-04): `docs/launch/social.md` and `docs/launch/product-hunt.md` now say **Monday
  2026-12-07**, 00:01 PT (03:01 ET), and carry the Discord invite (https://discord.gg/jek3qUzUzv).
  The X thread moved from 03:15 ET (the quietest hour for a US and Canada audience) to 08:00 ET
  (section 3); the maker's first comment on Product Hunt still goes up at 03:05 ET.
- Done (2026-12-04): `v0.1.1` is tagged on the public repository, and it is cut again from the final
  commit on Sunday 2026-12-06, before 00:01 PT, by the maker's publish routine (the release workflow
  builds it). The awesome-selfhosted four-month clock (section 4.5) and every "first release" claim
  start at that tag. `.github/ISSUE_TEMPLATE/` has a bug report and an app idea form, and points
  questions to Discord.
- Done (2026-12-04): the launch film is on YouTube (https://youtu.be/M4RVYS5DN8o, unlisted until the
  launch, then public) and in the Product Hunt gallery.

---

## 1. What works now (evidence, and what backfires)

### 1.1 Evidence

| Finding | Source |
|---|---|
| **Hacker News, measured.** 138 AI/LLM-tool launches from 2024-2025: mean about 121 stars in 24 h, 189 in 48 h, 289 in 7 days; the paper says medians are much lower (a few viral launches pull the mean up). HN score is the strongest predictor; posting between 12:00 and 17:00 UTC (7:00 to 12:00 ET in December) did best; the "Show HN" tag gave no significant advantage after controls; license and topic tags barely mattered. Caveats: observational, AI tools only, n=138. | [Launch-Day Diffusion, arXiv 2511.04453](https://arxiv.org/html/2511.04453v1) |
| **Plane (open-source Jira alternative).** Their fifth HN post was the one that worked ("Open source alternative to Atlassian's Jira"): about 7,000 stars, roughly 3x Reddit and Twitter combined. Before that: private friends-and-family beta, Discord with only `#general` and `#feedback`, replies "within minutes", Reddit (r/selfhosted first) with release-note posts (one GitHub Sync post: about 100 upvotes and 300 stars), and a Better Programming article as the top traffic source. Release notes were structured Highlights / Features / Visual aids / Improvements / Bugs, each bullet linked to its PR; they say visual aids cut how-to questions by about 50%. A noted mistake: no support forum early. | [Plane: how we got to 20k stars](https://plane.so/blog/how-we-got-to-20k-github-stars) |
| **PostHog.** Spent about $1K early to get the first stars (they say so); a strong HN launch put them on GitHub Trending, which brought more users; their niche repo tags hid the repo until fixed. Advice: retention over launch spikes. | [PostHog: After the HN launch](https://posthog.com/blog/after-the-hn-launch) |
| **HN launch mistakes.** Salesy titles, linking a landing page instead of the README/repo, no images, wordy text (drafts shrink about 30% when cut), asking for upvotes (HN detects rings), ignoring the comments. First post often flops and a second does better. | [Lucas Costa: How to do a successful HN launch](https://www.lucasfcosta.com/blog/hn-launch); founders' first-flop reports in [this search](https://www.indiehackers.com/post/front-page-of-hn-the-full-postmortem-traffic-lessons-surprises-cbe9e0a7f6) (unverified blog posts) |
| **AFFiNE / Infisical via Reddit.** A former AFFiNE team member (who sells growth playbooks, so self-reported) says Reddit (r/selfhosted, r/opensource, r/programming) was the biggest early star source. Infisical has a "3000 stars in 2 months" retrospective that I could not fetch (404 on the `.md` URL); read it by hand: [infisical.com/blog/how-we-got-3000-github-stars-in-2-months](https://infisical.com/blog/how-we-got-3000-github-stars-in-2-months). | [dev.to AFFiNE post](https://dev.to/iris1031/i-led-affine-from-0-to-60k-github-stars-here-are-my-open-source-growth-playbooks-2pho) |
| **Newsletters.** selfh.st takes submissions through a form at `selfh.st/submit/` (no published criteria); Changelog News has a submit page (`changelog.com/news/submit` per search; `/submit` returned 404). | [selfh.st about](https://selfh.st/about/), [search result](https://changelog.com/news/submit) |
| **Product Hunt.** Official launch guide has eight articles (how it works, what gets featured, goals and date, product page, how to promote "and what to avoid", during/after, relaunch, FAQ/myths); read articles 3, 5, 6 yourself. Third-party guides say asking for upvotes breaks PH rules and that removed votes are a real thing; the best-day advice conflicts (one dataset claims Saturdays rank easiest; PH's own stance as relayed is "when you're prepared"). | [PH launch guide index](https://help.producthunt.com/en/collections/19793093-launch-guide), [secondhand summaries](https://www.producthunt.com/p/databox/i-ve-analyzed-all-2026-ph-launches-to-find-the-best-day-to-launch-saturday-wins-and-it-s-not-close-2) |
| **Immich, Coolify, Dokploy, Open WebUI, Ollama, n8n, Zed, Dub, Cal.com, Supabase.** I found **no first-hand launch retrospectives** for these in search (only comparisons and listings). I am not claiming tactics for them. | searches 2026-12-04 |

### 1.2 What this means for OwnWing

1. HN and Reddit produce the stars; Product Hunt produces visits and sign-ups, not necessarily repo stars. Plane and AFFiNE both lean on Reddit + HN.
2. Visuals beat text: screenshots/GIFs in the README and posts (Plane's release-notes finding; HN guide above).
3. Be present: reply within minutes on day one (Plane's Discord habit, HN guide).
4. A first HN post can flop; plan a second, different-angle Show HN a few weeks later (not a repost within days).
5. Fix repo topics and README first (PostHog).

### 1.3 What backfires (rules, quoted)

- **HN:** "Please don't ask friends to upvote or comment." "If your work isn't ready for users to try out, please don't do a Show HN." "Don't post quickly-generated one-offs." Show HN is not for landing pages, sign-up pages or "Foo 1.3.1 is out" updates; make it easy to try "ideally without barriers such as signups or emails." The guidelines also say not to post "generated or AI-edited text" in comments. Titles: no caps, exclamation marks or praise. ([Show HN rules](https://news.ycombinator.com/showhn.html), [HN guidelines](https://news.ycombinator.com/newsguidelines.html)). So: write every HN comment by hand.
- **Product Hunt:** no vote asking, no vote groups, no mass DMs (secondhand, see table). Share the link as "try it / tell me what you'd build", never "please upvote".
- **r/opensource (reported Oct 24-26 2026):** bans projects that use AI, were made with AI or are intended for AI; requires a year of maintenance, an established community and about three contributors; account at least one year old. OwnWing is new, solo-maintained and agent-centric: **do not post there** ([The Register](https://www.theregister.com/a/5305392)). Note the mods' own caveat that enforcement is subjective; still, not worth the risk.
- **r/selfhosted [VERIFY]:** a moderator announcement (as quoted on [Lemmy](https://lemmy.world/comment/24387869)) says promotion needs active participation in the community, no more than 10% of your posts or comments may be self-promotional, with an exemption for fully open-source, fully self-hostable projects "as long as you continue to engage in comments"; sidebar rule 7 asks for an account at least 30 days old. A separate search snippet (October 2026, not confirmed) says projects younger than about three months go in a weekly **New Project megathread** and the template asks for an "AI involvement" field ([Dev summary](https://daily.dev/posts/is-vibe-coding-killing-our-interest-in-new-self-hosted-apps--o20h5wewo)). Treat OwnWing as megathread-only until the live sidebar says otherwise.
- **r/homelab [VERIFY]:** a moderator announcement (mirror, undated) says software projects need the "Project: Software" flair, AI-usage disclosure in the flair and the text, and an explanation of why it matters to r/homelab members.
- **r/ClaudeAI, r/LocalLLaMA:** I could not retrieve their rules. r/LocalLLaMA is about running local models; OwnWing is not that (Photos' models are optional), so skip it.
- **awesome-selfhosted:** not eligible for four months (4.5). Submitting early gets the PR closed.
- **Account problems:** one 2025 post reports a 13-star launch where X, HN and Reddit were all blocked by account issues ([dev.to](https://dev.to/flowskill/what-a-quiet-launch-actually-measured-4abe), unverified). Check this weekend that the HN, Reddit, X and dev.to accounts can post. A brand-new Reddit account will hit the 30-day rule.

---

## 2. Discord server blueprint

**Principle.** Plane ran its first months on two channels and answered within minutes; Discord itself advises few default channels, short rules and a few onboarding questions, and warns each extra join step loses people ([Discord: community setup](https://discord.com:2083/community/getting-set-up)). So: small at launch, grow when traffic asks for it. About 12 channels, not 30.

**Server name:** OwnWing. **Icon:** the app mark from `docs/brand/`. **Invite:** a permanent link that never expires, set to "Community" server type.

### 2.1 Categories and channels

```
START HERE
  #welcome          read-only. What OwnWing is, links (site, repo, docs), the 3 rules, roles guide.
  #rules            read-only. The full rules (below).
  #announcements    read-only, Announcement channel. GitHub releases arrive here via webhook.
  #changelog        read-only. Maker's plain-words release notes (copy of Plane's structure).

COMMUNITY
  #general          anything about OwnWing and running a home server.
  #introduce-yourself   who you are, your hardware, which apps you installed.
  #show-your-extension  the apps people build with their agent. Screenshots encouraged.
  #off-topic

HELP
  #install-help     Forum channel. One post per problem; tags: Docker, Linux, NAS, macOS, Windows, Android, iPhone, Other.
  #agent-and-mcp    Forum channel. /ownwing init, coding agents, MCP gateway, extensions built by agents.
  #feature-requests Forum channel. Tags: Photos, Files, Notes, Calendar, Reminders, Contacts, Extensions, Apps.

BUILD
  #contributing     how to help; good-first-issues; PR questions.
  #extension-dev    SDK, screens-as-data, manifests, validators.
  #github-feed      GitHub webhook: issues, PRs, discussions (noisy; muted by default).

STAFF (hidden)
  #mod-log          Automod alerts.
  #maker-notes      the owner's launch to-do.
```

Channel topics (paste into each channel's topic):

- `#welcome`: "OwnWing: your agentic private cloud. Free, open source (MIT). ownwing.app | github.com/ownwing-app/ownwing"
- `#install-help`: "One post per problem. Include your OS, `./ownwing doctor` output and the failing command. Never paste secrets, tokens or your .env."
- `#agent-and-mcp`: "Setting up with Claude Code, Codex, Cursor and others; /ownwing commands; the MCP gateway; building extensions with an agent."
- `#show-your-extension`: "What did your agent build? Show the screen, say what you asked for."
- `#feature-requests`: "Tell us what your home is missing. One idea per post; search first."
- `#contributing`: "New here? Pick an issue labelled good first issue, say you'll take it, ask anything."

Forum channels are chosen deliberately: Plane's own noted mistake was having no support forum early. Pin a post in each forum with "how to ask".

### 2.2 Roles (few, no levels)

| Role | Who | Notes |
|---|---|---|
| Maker | owner | admin |
| Maintainer | trusted contributors, later | manage messages, threads |
| Contributor | anyone with a merged PR | cosmetic colour; given by hand each release |
| Extension builder | anyone who posted in #show-your-extension with a working extension | by hand or self-assigned via onboarding |
| Early adopter | first members through 2026-12-31 | cosmetic; self-assigned at join, closes 2027-01-01 |
| Installer (self-pick) | onboarding answers below, used only to ping the right people | no permissions |

### 2.3 Welcome message (`#welcome`, pin it)

```
Welcome to OwnWing.

OwnWing is a self-hosted private cloud (Photos, Files, Notes, Calendar, Reminders, Contacts) with native iPhone, Android, Mac and Windows apps and one sign-in. Your coding agent sets it up (`npx ownwing install`, then `/ownwing init`) and builds the small apps your home needs as extensions. Free and open source (MIT).

I'm the maker (a PhD student who kept rebuilding the plumbing for a home server). I read everything here.

Start here:
- Stuck installing? Open a post in #install-help.
- Want an app your home is missing? #feature-requests, or build it: #show-your-extension.
- Want to contribute? #contributing.

Links: ownwing.app | github.com/ownwing-app/ownwing | docs in the repo's /docs
What's available today: the web apps; the Android APK on GitHub releases; iPhone builds yourself for now (TestFlight and the App Store coming soon); Mac and Windows build from source.
```

### 2.4 Rules (short; screening text) and full text in `#rules`

Screening (must accept before talking; keep to 4 lines):

```
1. Be kind. No harassment, hate or personal attacks.
2. Never post secrets: passwords, tokens, .env files, private keys, other people's photos.
3. Stay on topic; use the right channel; search before you ask.
4. No unsolicited promotion or DMs. Show your own work in #show-your-extension.
```

Full `#rules` adds: security issues go to GitHub's private vulnerability reporting, not Discord (see `SECURITY.md`); no piracy; moderators' decisions are final; English first, other languages welcome in threads.

### 2.5 Onboarding (Server Settings > Onboarding; needs desktop)

Default channels: `#welcome`, `#announcements`, `#general`, `#introduce-yourself`, `#install-help`. Everything else is assigned by answers. Discord notes the whole flow is configured on desktop only; preview it as a new member before the launch.

Question 1 (single choice): "What brings you here?"
- "I run a home server / NAS" -> `#install-help`
- "I want to build extensions with my coding agent" -> `#agent-and-mcp`, `#extension-dev`, `#show-your-extension`
- "I want to contribute code" -> `#contributing`, `#extension-dev`, `#github-feed`
- "Just looking" -> `#general`, `#show-your-extension`

Question 2 (multi-choice, optional): "What do you run it on?" Linux server, NAS, Mac, Windows PC, Raspberry Pi/mini PC, not yet. Gives the roles used for pings and for filtering `#install-help` triage.

Question 3 (multi-choice, optional): "Which phones?" iPhone, Android. Used to announce app availability (iPhone/App Store) to the right people.

### 2.6 Bots (free; start with none)

- **Built-in first:** Community mode, Rules Screening, Onboarding, Server Guide, Forum channels, AutoMod (block invite links, mention spam, a keyword list for crypto/phishing). All free, no bot to host.
- **GitHub -> Discord needs no bot**, only a webhook (2.7).
- **Optional, later:** a free ticket/ reaction-role bot is unnecessary at this size. Add a bot only when a manual chore recurs weekly. Don't give any bot Administrator.

### 2.7 GitHub webhooks

Discord accepts GitHub's native payload at a `/github` endpoint ([community guides](https://dev.to/inezabonte/how-to-get-github-notifications-on-your-discord-server-2j9o); Discord's own article is generic and does not show the suffix, so test it).

1. Discord: `#announcements` > Edit channel > Integrations > Webhooks > New Webhook, name "OwnWing releases", copy the URL.
2. GitHub: repo Settings > Webhooks > Add webhook. Payload URL = the Discord URL with `/github` appended. Content type `application/json`. Leave the secret empty (Discord does not verify signatures). Choose "Let me select individual events": **Releases** only.
3. Make a second webhook into `#github-feed` for Issues, Pull requests, Discussions, Stars (optional). Mute that channel by default in onboarding.
4. The "Test" ping can return an HTTP 400; ignore it and publish a pre-release to check. Treat the webhook URL as a secret.
5. Make `#announcements` an Announcement channel so other servers can follow it.

Done (2026-12-04): `#github-feed` gets releases, issues, pull requests, discussions and stars from
`ownwing-app/ownwing`, and pull requests and releases from `ownwing-app/ownwing-store`.

README badge (the invite is https://discord.gg/jek3qUzUzv; the server ID is 1578513955834298388):
`[![Discord](https://img.shields.io/discord/1578513955834298388?logo=discord&label=Discord)](https://discord.gg/jek3qUzUzv)` (enable the server widget so the count works).

### 2.8 How comparable projects do it (only what I could confirm)

- **Plane:** started Discord on day one of the (private) repo with 20 invites, only `#general` and `#feedback`, referrals from active users brought more than five members a week early on ([Plane](https://plane.so/blog/how-we-got-to-20k-github-stars)).
- **Immich:** Discord created 2022-05-25, described as the hub for support, running Immich, contributing and release announcements, with a `#contributing` channel referenced in its docs; I could not retrieve the channel list ([Discord listing](https://discord.com/servers/immich-979116623879368755)). The shape above follows that description, not a verified layout.
- Coolify, Dokploy, Open WebUI: Discord exists; structure not verified, so no claims.

Seed it before Monday: invite 10 to 20 people you already know (your Mila and Polytechnique colleagues, family, the early testers) on Sunday so it is not empty. Do not invite people from a vote-trading group; real people only.

---

## 3. Launch-week calendar

Moved to `docs/launch/social.md` § 10, with every post it schedules (updated 2026-12-05).

---

## 4. Ready-to-paste drafts

Truthfulness rules: say plainly what works today (web apps, Android APK, iPhone build-yourself, Mac and Windows from source). **[OWNER]** marks facts only you can fill. Replace `<PH_LINK>`.

### 4.1 Show HN and 4.2 Reddit

Moved to `docs/launch/social.md` § 4 and § 5 (2026-12-05): the title, the talking points and the
rules as they stand now. HN forbids generated or AI-edited text, and r/selfhosted takes new projects
in its weekly megathread with an AI disclosure, so the maker writes those posts in their own words.

### 4.3 dev.to / Hashnode article (full draft, about 800 words)

Publish Wed Dec 9 evening; Hashnode copy with canonical URL back to dev.to. Add 1 hero screenshot, the GIFs from 4.7 and the repo link. Tags: `selfhosted`, `opensource`, `ai`, `homelab`.

**Title:** The idea took a weekend, the plumbing took a month: why I built OwnWing

```
I've had a home server for some time, and I could never find the apps I actually wanted. So I kept building my own: a photo library, a drive, a finance tracker, a dashboard. Each started as a good weekend.

Then came everything around the idea. Every new app needed users and sign-in. Backups. A reverse proxy and HTTPS. Sync, because a family doesn't use a web page. A phone app, because a family really doesn't. The idea took a weekend; the plumbing took a month. And a small extension for one thing my family needed (a chore list for the kids) was harder still, because each time I had to decide again how it would sign people in and where its data would live.

So I stopped writing apps and built what sits under them.

## What OwnWing does once

- **One sign-in.** OwnWing ID is a single OpenID Connect provider for every app and device: passkeys, a passcode, two-step codes, Face ID or a fingerprint on the phone, and extra confirmation for sensitive actions.
- **One stack.** One Docker Compose file, one command for backups and updates, a front door with HTTPS.
- **Plain files.** Photos and Files show the same folders you can open in a terminal. Every event is an .ics file, every contact a .vcf, and CalDAV, CardDAV and WebDAV work with the clients you already have.
- **Native apps.** iPhone and Android apps without web views, and Mac and Windows apps that put Files in Finder and Explorer.

Out of the box you get Photos, Files, Notes, Calendar, Reminders and Contacts. You can bring your stuff: Google or Outlook calendars (as .ics), notes from Notion, Evernote and Google Keep.

## The agentic part

Setting up a home server is where most people give up, so OwnWing sets itself up with the coding agent you already use. You run `npx ownwing install`; it starts Claude Code, Codex, Cursor or another agent on `/ownwing init`. The agent looks at your machine first (Docker, drives, memory, ports), asks a few questions, shows you a plan, and only builds after you say go. It doesn't ask for your passwords or sudo, and it never formats a drive or deletes files.

After that, you describe the app you want: "a recipes app for our family", "a chores board for the kids". The agent writes it as an OwnWing extension, with sign-in, roles, storage and screens already there.

The screens are the interesting design choice. An extension doesn't ship a phone app. It describes its screens as data (a document of blocks, rows, forms and actions) and every client draws that data natively. So the extension shows up on the web, on the iPhone and on Android with no extra code. I think this is what makes "an app for one household" affordable.

For your own agents, an MCP gateway lets them search and act inside the apps with grants you choose app by app, through the same rules and audit as everything else.

## What works today, and what doesn't

The web apps work in any browser. The Android APK is on GitHub releases. The iPhone app comes to TestFlight and the App Store soon, so for now you build it with Xcode and a free Apple ID. Mac and Windows build from source. There is no built-in off-site backup and no email. It runs my family's calendar, photos and files, and it's new software guarding family data, so read SECURITY.md and test a restore before trusting it.

## Why open source, and what I'd like from you

I think this is worth more shared than kept. It's MIT, so a community can make useful little apps for their homes instead of fighting setup. If you try it, three things help most: tell me where the install surprised your coding agent, build one extension and tell me what the SDK got in your way, and say which small app your home is missing.

Code: https://github.com/ownwing-app/ownwing
Site: https://ownwing.app
Discord: https://discord.gg/jek3qUzUzv
```

### 4.4 Newsletter pitches

**selfh.st** (form at `selfh.st/submit/`; criteria unpublished; ask for the project section, not an ad):

```
Project: OwnWing (https://github.com/ownwing-app/ownwing), MIT.
One-line: a self-hosted private cloud (Photos, Files, Notes, Calendar, Reminders, Contacts) with native iPhone/Android apps, Mac/Windows file sync and one OIDC sign-in, that your coding agent installs and extends.
Why it may interest your readers: new apps are "extensions" whose screens are data drawn natively on every device; an MCP gateway lets your own agents use the apps; files stay plain folders and open formats (CalDAV/CardDAV/WebDAV).
Status: first release is 2026-12-07; web apps and the Android APK work today; iPhone builds yourself now (TestFlight and the App Store coming soon); Mac/Windows from source.
Contact: https://discord.gg/jek3qUzUzv or https://github.com/ownwing-app/ownwing/issues. Screenshots: https://github.com/ownwing-app/ownwing/tree/main/docs/launch/gallery. Film: https://youtu.be/M4RVYS5DN8o.
```

**Changelog News** (submit page; they want something newsworthy, so lead with what's different):
```
OwnWing is an MIT-licensed home server stack whose setup and extensions are done by your coding agent: `npx ownwing install` starts Claude Code/Codex on `/ownwing init`, and later the same agent writes apps as extensions whose screens are JSON drawn natively on web, iPhone and Android. First release 2026-12-07. https://github.com/ownwing-app/ownwing
```

**Console.dev, TLDR:** submission routes not verified; go to their sites for the current form. Use the Changelog text above, 2 sentences max, with the repo link. Don't pay for a slot at launch.

### 4.5 awesome-selfhosted (do not submit yet) and awesome-mcp-servers

**awesome-selfhosted: not eligible until about 4 months after the first tagged release.** Its CONTRIBUTING says the project "was first released more than 4 months ago", counted from the first release (not the first commit); also needs working installation instructions, active maintenance, free/open-source licence, and not to be already listed ([CONTRIBUTING](https://raw.githubusercontent.com/awesome-selfhosted/awesome-selfhosted-data/master/CONTRIBUTING.md)). If the first tag is made 2026-12-07 or earlier, the earliest date is about **2027-04-07**; put it in the calendar.

**I did not write the entry.** The same CONTRIBUTING says machine- or LLM-generated submissions are not allowed, the PR template has a checkbox attesting a human wrote it, and it asks agents not to draft entries or PR text for a person to submit. Respect that: you write it by hand in April, from `.github/ISSUE_TEMPLATE/addition.md` in `awesome-selfhosted-data` (file `software/ownwing.yml`, kebab-case; the page itself does not list the software fields). Facts from the rules to keep in mind: the description is short, no words like "open-source", "free" or "self-hosted", add "(alternative to ...)" if useful, and note any non-English docs; there is no restriction against the Mac/Windows/phone clients since the server is the product. Open an issue instead of a PR if you are unsure; they tag, not close, issues for young projects.

**awesome-mcp-servers** (punkpeye): eligibility from its CONTRIBUTING: a public GitHub repo for a server users run themselves; entries alphabetical inside a category; one line, repo link, concise description; the PR must include a **backlink to your Glama listing** (glama.ai/mcp/servers), which is checked before merging ([CONTRIBUTING](https://raw.githubusercontent.com/punkpeye/awesome-mcp-servers/main/CONTRIBUTING.md)). Steps: (1) check that Glama has indexed the repo and add its badge or link to the README, (2) open the PR in the section that fits (likely a file-system/files or "other tools" category; check the list), (3) say in the PR description where the backlink is.

Entry line (the CONTRIBUTING I fetched does not give the emoji legend; copy the pattern and legend from the current README of the list before submitting, and fix the language/scope icons):
```
- [ownwing-app/ownwing](https://github.com/ownwing-app/ownwing) 🏠 - Gateway for the OwnWing self-hosted private cloud: lets your agent search and act in Photos, Files, Notes, Calendar, Reminders and Contacts with per-app read/write grants and the same audit as the apps.
```
(`npx ownwing mcp` is the stdio bridge; confirm the gateway's host language for the icon.) Also consider the MCP registry and Glama listing, as they are discovery paths by themselves.

### 4.6 GitHub repo polish checklist (do on Saturday)

- [x] Repo public, **description** one line, **homepage** `https://ownwing.app`.
- [x] **Topics** (20, 2026-12-04) (PostHog's lesson: tag carefully; searchable terms, not niche ones): `self-hosted`, `selfhosted`, `private-cloud`, `homelab`, `photos`, `file-sharing`, `notes`, `caldav`, `carddav`, `webdav`, `mcp`, `model-context-protocol`, `ai-agents`, `claude-code`, `docker-compose`, `open-source`, `rust`, `swiftui`, `jetpack-compose`.
- [x] **Social preview** (`og.png`, 2026-12-04) image (1280x640 recommended by GitHub): re-check that `docs/site/public/og.png` has the right size and renders on a dark background.
- [x] **Release** `v0.1.1` (notes in `docs/launch/release-notes/v0.1.1.md`) with notes in the Plane format (Highlights / Features / Visual aids / Improvements / Bugs, each linked), `SHA256SUMS`, APK attached.
- [x] **Discussions on** (GitHub's default categories) with categories: Announcements, Q&A, Ideas, Show and tell (screens of extensions).
- [x] **Issue templates** (bug, idea; questions to Discord) (`.github/ISSUE_TEMPLATE/`): Bug (OS, `./ownwing doctor` output, steps, logs minus secrets), Feature request, Extension idea; a `config.yml` with `blank_issues_enabled: false` and contact links: Discord, Discussions, private security advisory (SECURITY.md).
- [x] **Labels:** (2026-12-04: issues #1 to #10, three `good first issue`, seven `help wanted`) `good first issue`, `help wanted`, `docs`, `extension`, `ios`, `android`, `desktop`, `needs-repro`. Label 10 issues `good first issue` with a sentence on where to start (`tools/agent/trees/*.md` have "Common changes").
- [x] `CONTRIBUTING.md` (exists), `CODE_OF_CONDUCT.md` (exists), `SECURITY.md` (exists): link all three from the README top.
- [x] **PR template** with the checks from `tools/agent/runbooks/checks.md` (`tools/scripts/agent/checks.sh <area>`) and the parity rule.
- [x] **README top**: badges (license MIT, latest release, Discord, GitHub stars optional), one hero image or the 30-second GIF directly under the title, then the "What works today" table. Keep the story, but make the first screen show the product before the maker's story.
- [ ] **Releases webhook** into `#announcements` after Tuesday (until then each re-cut of `v0.1.1` would announce again; `#github-feed` gets them now); Discord invite badge in README (done).
- [x] **Pinned repos / profile README** (the organization's `.github` profile, both repos pinned) links to OwnWing.

### 4.7 30-second demo ideas (HN guide and Plane: visuals work)

1. **Install in 30 s:** `npx ownwing install` -> agent asks 3 questions -> plan -> "up" -> setup link (speed-up cut, real run, labelled).
2. **"A recipes app for our family":** prompt to the agent -> `ext new` -> the extension appears in the launcher on web, iPhone sim and Android emulator at once. The best single GIF.
3. **One sign-in:** Face ID on the iPhone opens every app (screen recording of the real device).
4. **Photos backup from the phone** to the family library, then the same photo in Finder via the Mac app.
5. **MCP:** an agent in a terminal asks "what's on my calendar Friday and move my dentist reminder", with the per-app read/write grant screen shown first.
6. **Import:** Google Calendar `.ics` + Notion export into Notes in 15 s.
7. **The screens-as-data trick:** split screen, a JSON screen document on the left, the same screen on web / iPhone / Android on the right.
Make each GIF under 10 MB for the README and as MP4 for X; reuse the HyperFrames launch film assets in `docs/launch/film/`. All shots on `./ownwing demo` data only (no real photos or names).

---

## 5. Follow-through after launch

### 5.1 Changelog cadence

- **Weekly** (Monday) during the first 8 weeks, then every two weeks: a GitHub release with notes in the Plane structure, copied to `#changelog` by hand (the webhook posts the release itself). Credit every contributor by handle.
- Until after Tuesday 2026-12-08, a fix re-cuts the one release, `v0.1.1`, the same day; patch releases (`v0.1.x`) after that.
- Each release note = one screenshot or GIF. Plane ties release notes to its main promo calendar (12 releases produced about 105 post opportunities across 5 channels, by their count); copy the habit, not the number: one release -> one X post, one Discord post, one Reddit comment when it's genuinely newsworthy.
- Keep `tools/agent/parity.md` rows visible in the notes ("iOS later" dated rows turn into promises).

### 5.2 Community calls

- A **monthly 45-minute call** on Discord stage or a video link, with a public agenda in `#announcements`: 10 minutes of what shipped, 20 of a live demo (an extension built live by an agent), 15 of questions. Notes posted afterwards. Start with a **weekly 30-minute office hours** for the first month while questions are many, then drop it to monthly. Record only with consent.
- Reply targets: Discord and issues first reply under a day on weekdays (Plane's "within minutes" is a day-one posture, not forever).
- After 4-6 weeks, if two or three regulars appear, give them the Maintainer role and triage rights.

### 5.3 Contributor onboarding

- `CONTRIBUTING.md` opens with "your first change in 30 minutes": clone, `./ownwing init`, dev server for one app (the AGENTS.md table), run `tools/scripts/agent/checks.sh <area>`.
- 10 `good first issue`s with files named (from `tools/agent/trees/*` Common-changes tables). Translations are an easy door: `tools/scripts/i18n/i18n` and 53 languages; a "fix my language" issue per language.
- **Extension gallery:** a `docs/extensions-gallery.md` or a Discussions category listing community extensions with a manifest and a screenshot; every merged listing earns the Extension builder role. This is the community engine the pitch promises ("a community builds useful apps"), so make it the main contribution path rather than core code.
- An issue triage rhythm: a weekly 30-minute pass labelling `needs-repro`, `good first issue`, `help wanted`; close stale after 30 days with a kind note.
- Second Show HN, 4-8 weeks later, only for something substantive (for example the App Store iPhone release plus the extension gallery); not "v1.1 is out" (HN says upgrades are not substantive enough).
- After 4 months: submit to awesome-selfhosted by hand (4.5).

---

## Sources

- [Show HN rules](https://news.ycombinator.com/showhn.html) | [HN guidelines](https://news.ycombinator.com/newsguidelines.html)
- [Launch-Day Diffusion (arXiv, Nov 2025)](https://arxiv.org/html/2511.04453v1)
- [Plane: how we got to 20k stars](https://plane.so/blog/how-we-got-to-20k-github-stars)
- [PostHog: After the HN launch](https://posthog.com/blog/after-the-hn-launch)
- [Lucas Costa: HN launch](https://www.lucasfcosta.com/blog/hn-launch)
- [AFFiNE playbook (dev.to, self-reported)](https://dev.to/iris1031/i-led-affine-from-0-to-60k-github-stars-here-are-my-open-source-growth-playbooks-2pho)
- [Infisical: 3000 stars in 2 months (not fetched)](https://infisical.com/blog/how-we-got-3000-github-stars-in-2-months)
- [The Register on r/opensource, Oct 2026](https://www.theregister.com/a/5305392)
- [r/selfhosted promotion rule (Lemmy quote)](https://lemmy.world/comment/24387869) | [daily.dev on r/selfhosted project threads](https://daily.dev/posts/is-vibe-coding-killing-our-interest-in-new-self-hosted-apps--o20h5wewo) | [posting guide](https://launchkit-5du.pages.dev/blog/how-to-post-on-r-selfhosted/)
- [awesome-selfhosted CONTRIBUTING](https://raw.githubusercontent.com/awesome-selfhosted/awesome-selfhosted-data/master/CONTRIBUTING.md) | [awesome-mcp-servers CONTRIBUTING](https://raw.githubusercontent.com/punkpeye/awesome-mcp-servers/main/CONTRIBUTING.md)
- [selfh.st about](https://selfh.st/about/) | [Changelog News submit](https://changelog.com/news/submit)
- [Product Hunt launch guide](https://help.producthunt.com/en/collections/19793093-launch-guide) | [PH best-day analysis (secondhand)](https://www.producthunt.com/p/databox/i-ve-analyzed-all-2026-ph-launches-to-find-the-best-day-to-launch-saturday-wins-and-it-s-not-close-2)
- [Discord community setup](https://discord.com:2083/community/getting-set-up) | [GitHub-to-Discord webhook guide](https://dev.to/inezabonte/how-to-get-github-notifications-on-your-discord-server-2j9o) | [Immich Discord listing](https://discord.com/servers/immich-979116623879368755)
