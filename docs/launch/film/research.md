# Why people leave the big clouds: research for the launch film

Why people say they want a private cloud, or leave Google Photos, Google Drive, iCloud and Dropbox, from
news reporting, community forums and one large survey of self-hosters (researched 2026-12-03). Reddit
refuses automated reads, so Reddit threads are cited through the reporting and forums that relay
them; Hacker News and Lemmy threads stand in where they carry the same discussion. Everything below
is paraphrased.

## 1. Price rises and storage caps

- Google ended free unlimited Google Photos backup on 1 June 2021: every new upload now counts
  against the 15 GB that Gmail, Drive and Photos share. Google itself said most people would fill it
  within about three years.
  [Google blog](https://blog.google/products/photos/storage-changes/),
  [CNBC](https://www.cnbc.com/2020/11/11/google-photos-unlimited-free-storage-ends-june-1.html)
- When that 15 GB fills, Gmail stops receiving mail and Photos stops backing up, so photos end up
  holding email hostage. [Google help](https://support.google.com/googleone/answer/6374270)
- Apple raised iCloud+ prices by 20–29% in the UK and many other countries in June 2023; the free tier
  is still the 5 GB it launched with in 2011, and there is no step between 200 GB and 2 TB, which
  forum regulars call a deliberate upsell.
  [MacRumors](https://www.macrumors.com/2023/06/27/apple-hikes-icloud-subscription-prices/),
  [TechRadar on the 5 GB tier](https://techradar.com/news/iclouds-free-tier-hasnt-improved-since-2011-5gb-just-isnt-enough-anymore),
  [MacRumors forum thread](https://forums.macrumors.com/threads/apple-hikes-icloud-subscription-prices-in-many-countries-around-the-world.2394320/page-7)
- The squeeze keeps coming: Google One rose in several countries in 2025 and again in July 2026;
  Dropbox's free plan was cut to three devices in 2019; and iOS 27 (2026) made shared albums count
  against iCloud storage, which they never did before.
  [Google One price update](https://support.google.com/googleone/answer/17251824),
  [Engadget on Dropbox](https://www.engadget.com/2019-03-14-dropbox-basic-three-device-limit.html),
  [MacRumors on iOS 27 shared albums](https://macrumors.com/2026/08/20/ios-27-shared-albums-eat-into-icloud-storage)

## 2. Locked out, and everything gone with the account

- The New York Times (Aug 2022) told of two fathers whose Google accounts were disabled after they
  photographed their toddlers' infections for a doctor; police cleared them, Google still refused to
  restore email, photos, contacts and phone number.
  [NYT](https://www.nytimes.com/2022/08/21/technology/google-surveillance-toddler-photo.html),
  [EFF](https://www.eff.org/deeplinks/2022/08/googles-scans-private-photos-led-false-accusations-child-abuse),
  [Hacker News thread](https://news.ycombinator.com/item?id=32538805)
- It keeps happening: in early 2026 reporting relayed Reddit posts of Google Photos users banned over
  ordinary family pictures (a freelancer's backup of 6,000 photos of his nieces and nephews; old
  baptism and pool photos), losing banking, work and camera access with the account.
  [PiunikaWeb](https://piunikaweb.com/2026/02/03/google-photos-false-csam-flags-users-locked-out/)
- This week's version: on 30 Nov 2026 Google called a viral account suspension "a mistake on our
  part" and Sundar Pichai promised an SMS fix for false-positive lockouts of Gmail, Photos and Drive.
  [TechRadar](https://techradar.com/computing/google-admits-its-been-banning-accounts-by-mistake-ceo-sundar-pichai-says-sms-fix-will-stop-lengthy-false-positive-lockouts-for-gmail-photos-and-drive),
  [Windows Latest](https://www.windowslatest.com/2026/11/30/google-admits-its-viral-account-ban-was-a-mistake-and-promises-an-sms-fix-but-losing-your-google-account-is-scarier-than-any-microsoft-365-outage/)
- Apple has its own versions: a 79-year-old locked out of years of family photos after wrong PIN
  attempts; a 16-year Apple ID holding about 3 TB lost to a phishing hijack that Apple would not
  return. Google also deletes accounts inactive for two years (since Dec 2023).
  [The Guardian via inkl](https://www.inkl.com/news/my-mum-is-locked-out-of-her-apple-ipad-and-can-t-get-her-photos),
  [Which?](https://www.which.co.uk/news/article/my-id-was-stolen-and-apple-refuses-to-give-it-back-andLp1Y8P4xf),
  [Google blog](https://blog.google/technology/safety-security/updating-our-inactive-account-policies/)

## 3. Privacy: scanning, AI reading your files, quiet defaults

- Apple's 2021 plan to scan iPhone photos on the device before iCloud upload drew a wide outcry from
  privacy groups; Apple paused it and dropped it in Dec 2022, saying scanning could open new attack
  vectors. [MacRumors](https://www.macrumors.com/2022/12/07/apple-abandons-icloud-csam-detection/)
- AI features read personal files: in July 2024 Gemini summarised a privacy expert's tax return in
  Drive unasked; Google Photos' "Ask Photos" builds face models of everyone in a library and lets
  humans review queries.
  [Tom's Hardware](https://www.tomshardware.com/tech-industry/artificial-intelligence/gemini-ai-caught-scanning-google-drive-hosted-pdf-files-without-permission-user-complains-feature-cant-be-disabled),
  [Notebookcheck](https://notebookcheck.net/Google-Photos-the-AI-search-needs-a-model-of-your-face.1404413.0.html),
  [Google privacy hub](https://support.google.com/photos/answer/15344015)
- Defaults switched on without asking: Dropbox's third-party AI toggle (Dec 2023, to OpenAI) and
  Apple's Enhanced Visual Search (Dec 2024, sending photo data to Apple) both caused alarm less over
  what they did than over not being asked.
  [The Register on Dropbox](https://www.theregister.com/2023/12/15/dropbox_ai_training/),
  [Simon Willison, "the AI trust crisis"](https://simonwillison.net/2023/Dec/14/ai-trust-crisis/),
  [The Register on Apple](https://www.theregister.com/2025/01/03/apple_enhanced_visual_search/)
- Among self-hosters, privacy is the second reason after hobby: 86% of 4,081 respondents to the 2025
  selfh.st survey ticked it (cost: 64%).
  [selfh.st 2025 survey](https://selfh.st/survey/2025-results/)

## 4. Lock-in: easy to get in, hard to get out

- Google Takeout hands photos back with the real dates in separate JSON files and the files stamped
  with the export day; a small industry of community repair scripts exists just to undo it.
  [ExifTool forum](https://exiftool.org/forum/index.php?msg=90811),
  [GooglePhotosTakeoutHelper Neo](https://github.com/Xentraxx/GooglePhotosTakeoutHelper_Neo),
  [Apple Community thread](https://discussions.apple.com/thread/256157477)
- There is still no iCloud Photos app for Android; Android users get a browser page that selects at
  most 1,000 photos at a time. [Android Central](https://www.androidcentral.com/transfer-apple-icloud-media-google-photos)
- Which? is suing Apple for £3bn on behalf of about 40 million UK users, arguing iCloud is built to
  trap iPhone owners and overcharge them.
  [Which?](https://www.which.co.uk/news/article/which-files-3bn-legal-claim-against-apple-for-competition-law-breach-aj8DE0j83Q41),
  [MacRumors](https://macrumors.com/2024/11/14/apple-uk-lawsuit-trapping-icloud-customers)

## 5. Families: caps, and iPhones and Androids that don't mix

- iCloud Shared Photo Library: six people at most, one library each, Apple devices only.
  [MacRumors guide](https://www.macrumors.com/guide/icloud-shared-photo-library)
- Google's partner sharing works with exactly one person; a Google One family plan shares the storage
  between up to six people, not the photos.
  [Google help: partner sharing](https://support.google.com/photos/answer/7378858),
  [Google help: family groups](https://support.google.com/googleone/answer/9004015)
- Apple only let Android and Windows relatives add to shared albums in 2026 (iOS 27), still through a
  browser, and the same release made those albums eat the owner's iCloud storage. Forum users add that
  2 TB runs out fast once a whole family's phones back up into it.
  [MacRumors](https://macrumors.com/2026/06/08/apple-brings-icloud-shared-albums-to-android),
  [MacRumors forum thread](https://forums.macrumors.com/threads/icloud-storage-prices-increased-in-10-countries-this-year.2445038/page-2)

## 6. Self-hosting today: slow, fiddly, and each app its own island

- It is a specialist's hobby: in the 2025 selfh.st survey 94% of respondents are men and 79% work in
  tech; 97% run containers, two-thirds need a reverse proxy, and most update by hand because updates
  break things. [selfh.st 2025 survey](https://selfh.st/survey/2025-results/)
- Updates do break things: photo-server users describe upgrades that broke their install even after
  reading the release notes, and some gave up over constant breaking changes.
  [Lemmy thread](https://lemmy.nekusoul.de/post/578774),
  [Cloudron forum](https://forum.cloudron.io/topic/15680/immich-broken-after-update-to-3.0.1)
- Too many logins: a self-hoster running services for the family asks how to stop every relative
  making an account and password on each one; the answers (authentik, Keycloak, LDAP) are called
  steep and involved. [Lemmy thread](https://next.lemm.ee/post/1667738)
- The family rarely comes along: posts describe relatives who tolerate the box but never use it, and
  the "spouse acceptance factor" as the real test.
  [noted.lol](https://noted.lol/lonely-reality-of-self-hosting/),
  [Tom's Spark Box](https://tomsparkbox.com/guides/self-hosting-for-non-technical-spouses)

## Also recurring

- **What if they change the rules?** Free tiers shrink, accounts expire after two years of inactivity,
  features move behind AI bundles: people want the rules to stop being someone else's.
  [Google help: Photos activity and storage](https://support.google.com/photos/answer/10100180)
- **Paying rent on your own memories:** the self-hosting write-ups keep coming back to idle terabytes
  at home versus a monthly fee forever.
  [Android Authority](https://www.androidauthority.com/google-photos-vs-immich-3628122/)

## What the film says

Ordered by how common and how strong the complaint is (price and space are the most common reason
people leave; a lockout is the strongest; self-hosting pain is what stops them doing it themselves):

1. **Storage full. Pay more.**
2. **One flag, and everything's gone.**
3. **Their AI reads your photos.**
4. **Easy in. Hard to leave.**
5. **Half the family can't join.**
6. **Ten apps. Ten passwords. Every weekend.**
