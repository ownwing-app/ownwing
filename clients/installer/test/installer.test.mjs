import assert from "node:assert/strict";
import { realpathSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { AGENTS, isCheckout, parseArgs } from "../bin/ownwing.mjs";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");

test("flags", () => {
  assert.deepEqual(parseArgs(["install", "--dir", "~/x", "--agent", "codex", "--no-launch", "-y"]), {
    cmd: "install", dir: "~/x", agent: "codex", ref: null, repo: null, url: null, yes: true, launch: false, login: false, logout: false,
  });
  assert.equal(parseArgs([]).cmd, "help");
  assert.equal(parseArgs(["--version"]).cmd, "version");
});

test("this repo is an OwnWing checkout", () => {
  assert.ok(isCheckout(repo));
  assert.ok(!isCheckout(join(repo, "clients", "installer")));
});

test(".agents/skills is .claude/skills, so every agent sees the same skills", () => {
  assert.equal(realpathSync(join(repo, ".agents", "skills")), realpathSync(join(repo, ".claude", "skills")));
});

test("every agent starts on the setup skill", () => {
  assert.equal(new Set(AGENTS.map((a) => a.id)).size, AGENTS.length);
  for (const a of AGENTS) assert.match(a.args().join(" "), /ownwing/);
});
