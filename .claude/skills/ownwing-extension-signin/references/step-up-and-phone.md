# Step-up and the phone's sign-in

Read when an action needs a fresh sign-in or Face ID, or when the extension has a native iPhone
module. Contract: `packages/contracts/auth/README.md` § Step-up, § The iPhone.

## Step-up (sensitive actions)

- **Web**: send the person to `/auth/login?prompt=login&next=…` (`begin(next, {prompt: "login"})`);
  on the callback accept it only if `now - claims.auth_time <= 60`, and remember the moment in the
  session for the gate. Same `sub` as the session.
- **Phone**: the module sends `X-OwnWing-Step-Up: <token>`; the server verifies it as a phone token
  (`nonce: null`, audience = your id), then `isFreshStepUp(claims, now, bioOnly)` and
  `claims.sub === session.sub`. Exchange tokens have no `acr` and never count.

## The phone's sign-in (only with a native module)

`POST /api/auth/phone {token, deviceName}`: `verifyOwnWingToken(token, {…, nonce: null})`, role check,
start a session (cookie or bearer) named after `deviceName`; a 401 makes the app exchange again
once. The module side: `ownwing-extension-ios`. Without a module the phone opens your web address
in Safari; nothing to build.
