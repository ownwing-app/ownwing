// One place for the site's facts: where the code lives, and the docs in reading order.
export const REPO = "https://github.com/ownwing-app/ownwing";
export const NPM = "https://www.npmjs.com/package/ownwing";
// the Store: ownwing.app/apps, fed by the Store repository
export const STORE = "https://github.com/ownwing-app/ownwing-store";
export const INSTALL = "npx ownwing install";
// the introduction video: served from this site (public/intro, under Pages' 25 MiB a file), and on YouTube
export const INTRO = { src: "/intro/ownwing-intro.mp4", captions: "/intro/ownwing-intro.en.vtt", poster: "/intro-poster.jpg", youtube: "https://youtu.be/M4RVYS5DN8o", length: "2:35" };
// the community
export const DISCORD = "https://discord.gg/jek3qUzUzv";
// the newest release's page: the APK, the .dmg, the Windows installer, SHA256SUMS
export const RELEASES = `${REPO}/releases/latest`;
// the stores' listings, once they exist (empty: the platform's guide instead)
export const STORES = { appStore: "", macAppStore: "", fdroid: "" };

// docs/<slug>.md, grouped and in the order a new owner reads them; a new doc gets a row here.
// The docs open on the first one (/docs/ redirects there: public/_redirects).
type Doc = { slug: string; label: string; blurb: string };
export const DOC_GROUPS: { title: string; docs: Doc[] }[] = [
  { title: "Get started", docs: [
    { slug: "coding-agents", label: "Set up with a coding agent", blurb: "npx ownwing install, then /ownwing init: your agent reads the machine, asks a few questions and builds the rest." },
    { slug: "install", label: "Install by hand", blurb: "The same three steps without an agent, on a laptop, a Linux server or a NAS." },
  ] },
  { title: "Run it", docs: [
    { slug: "configuration", label: "Configuration", blurb: "Every setting in .env: the domain, the folders, the ports, the apps." },
    { slug: "accounts", label: "Accounts", blurb: "People and kinds of account, passcodes, passkeys, two-step codes, devices and connected agents." },
    { slug: "languages", label: "Languages", blurb: "English and 53 more languages, chosen per person." },
    { slug: "backup", label: "Backup and restore", blurb: "What a backup holds, how to restore one, and moving to another machine." },
    { slug: "tailnet", label: "Away from home", blurb: "Reach your install over a private tailnet, so the phones sync outside the house." },
    { slug: "troubleshooting", label: "Troubleshooting", blurb: "The usual problems with starting, reaching the apps, accounts and updates." },
    { slug: "privacy", label: "Privacy", blurb: "What the apps collect (nothing for us), where your data lives, and what updates ask GitHub." },
  ] },
  { title: "Your devices", docs: [
    { slug: "iphone", label: "The iPhone app", blurb: "Build your own copy today; the App Store build is coming soon. Your server's certificates." },
    { slug: "android", label: "The Android app", blurb: "The native app from GitHub releases today; F-Droid is coming soon." },
    { slug: "mac", label: "The Mac app", blurb: "Your files in Finder, downloaded when you open them." },
    { slug: "windows", label: "The Windows app", blurb: "Your files in File Explorer, downloaded when you open them." },
    { slug: "sync-clients", label: "Sync clients", blurb: "Calendars, contacts and files in any CalDAV, CardDAV or WebDAV app, with app passwords." },
  ] },
  { title: "The apps", docs: [
    { slug: "calendar", label: "Calendar", blurb: "Calendars, the Family calendar, invitations, subscriptions and the phones' own calendars." },
    { slug: "reminders", label: "Reminders", blurb: "Lists, smart lists, shared lists and chores assigned to someone." },
    { slug: "contacts", label: "Contacts", blurb: "The family address book, synced with the phones, with faces from Photos." },
    { slug: "notes", label: "Notes", blurb: "Rich notes edited together live, offline on the phones." },
    { slug: "bring-your-data", label: "Bring your data", blurb: "Move in from Google, iCloud, Outlook, Notion, Evernote and Keep: what each app imports." },
    { slug: "mcp", label: "Ask your agent (MCP)", blurb: "Connect Claude Code or another agent to your apps, with the access you choose." },
  ] },
  { title: "Build", docs: [
    { slug: "extensions", label: "Build an extension", blurb: "Your own app in the stack: sign-in, roles, its own folder, the launcher and the iPhone." },
  ] },
];
export const DOCS = DOC_GROUPS.flatMap((g) => g.docs.map((d) => ({ ...d, group: g.title })));
// where "Docs" leads: the first doc, Set up with a coding agent
export const DOCS_HOME = `/docs/${DOCS[0].slug}/`;
