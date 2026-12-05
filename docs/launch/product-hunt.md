# OwnWing on Product Hunt: the launch kit

Everything the listing needs, ready to paste, and the day's checklist. Launch only once the
checklist in `tools/agent/design/ownwing.md` § Public readiness is done: the public repository, the first
release on every platform, the docs live on ownwing.app.

## The listing

**Name**: OwnWing

**Tagline** (60 characters at most; this one is 26):

> Your agentic private cloud

Alternatives, if the first is taken or reads wrong on the day:

- "A private cloud at home, set up by your coding agent" (52)
- "Photos, files, calendar and notes on your own server" (52)

**Links**: https://ownwing.app (the main link), the GitHub repository, the GitHub releases (the TestFlight link, F-Droid and the App Store once they exist), and the Discord server, https://discord.gg/jek3qUzUzv (for questions and for showing what your agent built).

**Topics**: Open Source, Privacy, Productivity, Self-hosted (or Developer Tools if it isn't
offered), Photography.

**Pricing**: Free (open source, MIT).

**Description** (260 characters at most; this one is 240):

> I kept building apps for my home server and redoing the plumbing every time. OwnWing does it once: one sign-in, native apps on every device, and a coding agent that sets it up and builds the apps your family describes. Free and open source.

## The gallery

Seven images at 1270 × 760 (Product Hunt's size), light mode unless noted, every one taken on a
scratch install filled by `./ownwing demo` (the made-up Alice: no real photo, name or file). The
first image is the thumbnail most people see: make it the whole story.

| # | Image | What it shows | Take it from |
|---|---|---|---|
| 1 | The family of devices | the web launcher on a laptop, the iPhone and an Android phone showing the hub, a Mac's Finder with OwnWing in the sidebar; the OwnWing mark and the tagline | composed from shots 2 to 6 |
| 2 | Photos | the timeline on the web, the iPhone's Photos beside it | Photos dev server and `tools/scripts/agent/mac.sh sim --route photos` |
| 3 | Calendar | the week view with the Family calendar on, and the iPhone's own Calendar showing the same events | Calendar on the web; an iPhone with the setup profile |
| 4 | Files on a computer | Finder (or Explorer) with OwnWing in the sidebar, a folder of cloud and downloaded files | the Mac and Windows apps |
| 5 | Notes | a shared note with two people's cursors, a checklist and a table | two browsers on the scratch install |
| 6 | Android | the hub, then Contacts synced into the phone's own contacts | the Android app on an emulator |
| 7 | It sets itself up | the terminal running `npx ownwing install` and the agent's `/ownwing init` questions; dark | a real run on a scratch machine |

Plus the **launch film** (made with HyperFrames, never Remotion) as the gallery's video: about 2.5
minutes (150 s, 1920×1080, plus a square cut; `docs/launch/film/README.md`), the problem, then each
app, then the coding agent, ending on `npx ownwing install`. Shorter cuts for X and the README are
cut from it.

## The maker's first comment

Plain text with simple bullets, no markdown bold (Product Hunt shows it as typed). 2394 characters.

> Hi Product Hunt, I'm the maker of OwnWing.
>
> I've had a home server for some time, and I could never find the apps I actually wanted. So I kept building my own: a photo library, a drive, a finance tracker, a dashboard.
>
> Every new app meant redoing everything: sign-in, users, backups, a reverse proxy, HTTPS, sync, a phone app. The idea took a weekend. The plumbing took a month. And a small custom extension for one thing my family needed was harder still.
>
> So I built the thing underneath. OwnWing started as that personal project, and it does the boring parts once:
>
> • One sign-in (OwnWing ID, Face ID on the phone) for every app
> • One stack, with backups and updates
> • Native iPhone, Android, Mac and Windows apps that draw an app's screens from data, so a new extension shows up on every device without writing a phone app
> • A coding agent that does the setup: npx ownwing install, then /ownwing init
>
> That's the agentic part. Describe the app you want ("a recipes app for our family", "a chores board for the kids") and your coding agent builds it as an OwnWing extension (./ownwing ext new), with sign-in, roles, storage and screens on every device already there. Your AI agents can use what's inside through the MCP gateway.
>
> Out of the box you get Photos, Files, Calendar, Reminders, Contacts and Notes, as plain files on your disk, with nothing opened to the internet. Bring your stuff: Calendar takes your Google or Outlook calendars (import an .ics export, or subscribe to its link) and Notes imports from Notion, Evernote and Google Keep. They're a start: your coding agent adds the custom apps your family needs.
>
> It has been running my family's life, and I think it's worth more shared than kept. OwnWing is free and open source (MIT) from today, so a community can make useful little apps for their homes instead of fighting setup and technicalities.
>
> You can use everything today. The web apps work in any browser, and the Android APK is on GitHub releases. The iPhone app comes to TestFlight and the App Store soon, so for now build it yourself with Xcode and a free Apple ID. The Mac app builds from source (it needs a paid Apple Developer membership) and so does Windows. F-Droid and the signed Mac and Windows downloads are coming soon.
>
> What's the one small app your home is missing? I'd love to hear it, and what you'd ask your agent to build first.

## Launch-day checklist

**The week before**

- [x] Every item of `tools/agent/design/ownwing.md` § Public readiness checked; the repository public,
  with its description, topics and the social preview image (`docs/site/public/og.png`).
- [x] The release live (2026-12-04, `v0.1.1`, cut again on each update until after Tuesday): the GitHub release with the APK (the public TestFlight link, F-Droid, the App Store and signed Mac and Windows downloads come after launch); each installed fresh on a clean
  device (the apps don't update themselves yet: the release notes say how to update).
- [x] ownwing.app (2026-12-04; the stores' links stay empty until they exist): the Downloads links filled in (`docs/site/src/lib/site.ts`, `STORES`), the docs
  read through on a phone, the launch film on the page.
- [ ] A fresh install from `npx ownwing install` on a clean machine, timed, start to the first
  photo backed up.
- [x] The gallery images and the film uploaded to a draft listing (2026-12-04); still to do: preview it on a phone.
- [x] Self-hunt, the launch scheduled for 00:01 Pacific on **Monday 2026-12-07** (03:01 Eastern).
- [x] Answers ready (`docs/launch/social.md` § 3, the reply bank) for the likely questions: why another self-hosted cloud, backups (the local
  disk; off-site is out of this launch, on purpose), security (`SECURITY.md`, the review), email
  (not in this launch), the MIT license, what the coding agent can and can't change, hardware it runs on.

**On the day**

- [ ] Monday 2026-12-07, 00:01 PT: the listing goes live; the maker's first comment posted at once.
  The rest of the week (HN, Reddit, dev.to, newsletters): `docs/launch/promotion.md`.
- [ ] Share the link where people already follow the project (no vote asking: Product Hunt
  forbids it).
- [ ] Answer every comment within the hour, all day; note each bug in an issue as it comes.
- [ ] Watch the install path: the issues, the npm downloads, the website's errors; a hotfix
  release (`v0.1.1` cut again: one commit, one release, until after Tuesday) if setup breaks for people.

**After**

- [ ] Thank the people who commented; a short post on what was learned.
- [ ] The issues from the day triaged into `tools/agent/status.md`.
