# Links contract

What Links' server answers its screens (the web, iPhone and Android renderers read them; `src/screens.ts`) and anything else that reads its JSON. The source of
truth is `src/app.ts` (§ The JSON API, `listsOf`) and `src/storage.ts` (`Link`); the fixtures here are
hand-written to that shape with made-up people and addresses. `test/app.test.ts` checks that a real
answer has exactly the fixture's keys, so the server and the fixture can't drift apart; an iPhone
module decodes the fixture in its own tests (`ios/Tests/`, when the extension has one).

## Sign-in on the phone

`POST /api/auth/phone {token, deviceName}` (JSON only): `token` is a five-minute OwnWing token from OwnWing
ID's token exchange, audience `links`, `amr ["device"]`, no nonce. It needs the `view` role.

| Answer | Body |
|---|---|
| 200 | `auth-phone.json`: `session` is a bearer for every later request (`Authorization: Bearer <session>`), valid `expiresIn` seconds (a day at most) |
| 401 | `{ok: false, error}`: a bad, expired or replayed token; fetch a new one and try once more |
| 403 | `{ok: false, error}`: no `view` role in Links |
| 415 | not JSON |

A 401 from any later request means the session ended (a day passed, a `revoke` event, a restart):
the app exchanges a new OwnWing token once. `DELETE /api/session` ends it.

## The lists

| Request | Answer |
|---|---|
| `GET /api/links` | `links.json`: `viewer` (who is asking, and `canEdit`: the `edit` role), `shared`, `mine` |
| `POST /api/links/shared` or `/api/links/mine` `{title, url}` | 201 `{ok: true, link}` (one `Link`); 400 without a title or an http(s) address; 403 `shared` without `edit` |
| `GET /api/links/<shared or mine>/<id>` | one `Link`; 404 no such link |
| `PATCH /api/links/<shared or mine>/<id>` `{title?, url?}` | 200 `{ok: true, link}`; 400 an empty title or a bad address; 404; 403 `shared` without `edit` |
| `DELETE /api/links/<shared or mine>/<id>` | `{ok: true}`; 404 no such link; 403 `shared` without `edit` |

Every write carries `X-OwnWing-UI: 1` (the renderers send it; a form on another site can't), else 403.

A `Link` is `{id, title, url, addedBy, addedAt}` (`addedAt` ISO 8601 with milliseconds). Errors are
`{ok: false, error}` with a sentence for a person. Change a field here, in `src/app.ts` and in the
module's Swift model in the same commit (`tools/agent/parity.md`).

## The screens

`GET /api/ui/home` (the manifest's `ui.entry`), `/api/ui/links/new`, `/api/ui/links/<shared or mine>/<id>` and
`.../edit`: screen documents (`application/vnd.ownwing.ui+json`, packages/contracts/ui/README.md) in the person's
language, built per request; `GET /api/ui/events` is their event stream (`changed`). They read and write the
routes above, so nothing here is separate data.
