# Links (the example extension): agent guide

Links is the template `./ownwing ext new` copies: a change here reaches every extension made after
it. It is an *adaptive* extension: it describes its screens as data (`src/screens.ts`, the SDK's builders) and the
web, iPhone and Android apps draw them natively; it has no web UI code and no iPhone package of its own. Change it with its test (`tools/scripts/agent/test-ext-new.sh`, the `ext-new` checks area) and keep
it small. The repo's rules are in the root `AGENTS.md`; the skills are `ownwing-extension-new` and
`ownwing-extension-signin`.

## Common changes

| The change | Where, in order | Watch for |
|---|---|---|
| Something every new extension should get | `extensions/example/src/*`, its tests, `tools/scripts/ext-new.py` if a name must be renamed (and the text it writes), `tools/templates/extension-ios` for the optional compiled phone module (`--ios`) | run `tools/scripts/agent/checks.sh example ext-new`; the generator renames by pattern (`rename_links`) |
| Sign-in, roles, events | `src/app.ts` § 1–3 with `@ownwing/sdk` | keep every sign-in test in `test/app.test.ts` |
| The phone's sign-in or the JSON API | `src/app.ts`, `contract/links.json` + `contract/README.md`, the shape test | the screens read this API (and a compiled iPhone module made with `ext new --ios` decodes these fixtures); every write needs `X-OwnWing-UI: 1` |
| The web renderer it serves | `config.webDir` (`LINKS_WEB`), `webRenderer` in `src/app.ts`, `Dockerfile` (its `web` stage builds `packages/sdk/react`), `npm run web` | one prebuilt renderer for every extension: change it in `packages/sdk/react` (`tools/agent/trees/ui.md`) |
| A screen, or what is on it (a row, a field, a swipe action, a button) | `src/screens.ts` (builders from `@ownwing/sdk/ui`; the extension skills explain the blocks), its route under `/api/ui/` in `src/app.ts`, `test/app.test.ts` (it validates every screen in four languages: no errors, no warnings) | a screen is built per request in the person's language (`t.t`), and `serve()` refuses an invalid one; text that goes inside an expression goes through `lit()`; a `repeat` key reads the repeat's own name (the validator warns) |
| The frame: top bar, title, search, the avatar and its menu | not Links': the web renderer draws it (`packages/sdk/react`, `ownwing-design` `references/app-shell.md`); the title, `toolbar` and `search` of a screen feed it | change the renderer for every extension, never one extension's frame |
| The page that can't be a screen (sign-in refused, no access) | `src/pages.ts` (`problemPage`), `src/app.ts` § 1 | it is drawn before anyone is signed in |
| An MCP tool or resource for coding agents | `src/mcp.ts` (`ownwingTool`, one per action; the resource `ownwing://links/link/<id>`), the storage it calls (`src/storage.ts`, whose `onChange` feeds subscriptions), `test/mcp.test.ts`; the path is the manifest's `mcp.path`, mounted in `src/app.ts` | the gateway's token is checked by `@ownwing/sdk/mcp` (audience, `act`, `access`): never take a person's own session there; a write tool needs `access: "write"`, a role check per list; `docs/extensions.md` § Your extension in coding agents |
| Its words | `t("links.<what>", …)`, then `tools/scripts/i18n/i18n extract` | the generator re-extracts under the new id |

## See it

```sh
tools/scripts/agent/checks.sh example ext-new
npm run web && npm run build
./ownwing ext preview example                # prints OWNWING_ID_ISSUER and OWNWING_ID_PUBLIC_KEY, and serves http://127.0.0.1:8788
PORT=3999 LINKS_DATA=$(mktemp -d) LINKS_USERS=$(mktemp -d) LINKS_WEB=web OWNWING_ID_ISSUER=… OWNWING_ID_PUBLIC_KEY=… node dist/server.js   # then open the preview
```

The preview signs in for you and draws the screens exactly as the apps do; `tools/scripts/agent/mac.sh sim --route ext/links` is the iPhone's
view (`tools/agent/trees/ui.md`).
