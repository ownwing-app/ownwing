# Accounts: OwnWing ID

OwnWing ID is the one sign-in for every OwnWing app, the phone and desktop apps and your extensions.
Nothing else keeps a password. It lives at `id.<your domain>`; on the phones the same screens are in
the app's Settings.

## People and kinds of account

The owner is the first account (made from the setup link, [install.md](install.md)). Others come from
OwnWing ID › **People** › **Add a person**: a name, a username, a kind of account and the apps they
may use. OwnWing ID makes an invite link (a QR code too) that works once; the person opens it,
chooses a passcode and can add quick sign-in.

| Kind | What it is |
|---|---|
| Admin | their own apps and data, and they manage people |
| Member | their own apps and data; they manage their own sign-in |
| Child | only what you allow; you look after their sign-in |
| Guest | no space of their own; only what is shared with them |

**Groups** give everyone in them the same apps (a "Family" group with Photos and Files, say), on top
of their own and within what their kind allows. **Roles** say what a person may do in each app
(their own library or only shared albums, for example) and come from the apps and extensions.

## How people sign in

- **Passcode**: at least 8 characters, used on a new device and to add a passkey.
- **Quick sign-in (passkey)**: Face ID, Touch ID, Windows Hello or a fingerprint. A passkey that
  syncs (iCloud Keychain, say) works on the person's other devices; otherwise it stays on the device
  it was made on.
- **Two-step codes**: optional. With them on, a passcode sign-in also asks for the 6-digit code from
  an authenticator app. Find them under Sign-in & security.
- **Sensitive actions** (adding an app password, connecting an agent, opening a locked note) ask
  you to confirm it's you again.

Lost passcode: an admin opens People › the person › **Reset** for a single-use link, or on the
server run the command in [troubleshooting.md](troubleshooting.md).

## App passwords

A calendar, contacts or files app that can't use OwnWing ID's sign-in gets an app password for one
device and chosen apps, which you can revoke alone ([sync-clients.md](sync-clients.md)).

## Devices and sessions

Sign-in & security › **Devices and sessions** lists each browser and each iPhone, iPad, Mac, Android
or Windows device signed in as you. Sign one out, or **Sign out everywhere else**, and it needs your
passcode or quick sign-in again. An admin can also reset a person's sign-in and sign them out
everywhere.

## Connected agents

Coding agents that use your apps through MCP appear under Sign-in & security › **Connected agents**,
with the apps each may read or change and when it was last used. **Disconnect** stops one at once
([mcp.md](mcp.md)).

## Activity

OwnWing ID keeps an audit log (the **Activity** page): sign-ins, resets, sign-outs and agent
connections.
