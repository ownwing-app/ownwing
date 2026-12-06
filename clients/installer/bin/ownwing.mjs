#!/usr/bin/env node
// npx ownwing install: puts OwnWing on this machine and hands the setup to a coding agent.
//
// It clones OwnWing, attaches its skills (.claude/skills, and .agents/skills for every other agent),
// finds the coding agents installed here and starts one on `/ownwing init`, the skill that reads
// the machine, asks where the drives, domain and apps go, then builds and starts the stack.
// No dependencies: Node's own modules only, so `npx` starts at once.
import { spawn, spawnSync } from "node:child_process";
import { accessSync, constants, existsSync, readdirSync, readFileSync, realpathSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, join, resolve } from "node:path";
import { createInterface } from "node:readline/promises";
import { fileURLToPath } from "node:url";

const PKG = JSON.parse(readFileSync(fileURLToPath(new URL("../package.json", import.meta.url)), "utf8"));
const REPO = process.env.OWNWING_REPO || PKG.repository.url.replace(/^git\+/, "");
const TTY = Boolean(process.stdin.isTTY && process.stdout.isTTY);
const COLOR = process.stdout.isTTY && !process.env.NO_COLOR;
const c = (code) => (s) => (COLOR ? `\x1b[${code}m${s}\x1b[0m` : String(s));
const bold = c("1"), dim = c("2"), green = c("32"), yellow = c("33"), red = c("31"), blue = c("34");

const say = (s) => console.log(`${dim("·")} ${s}`);
const good = (s) => console.log(`${green("ok")} ${s}`);
const warn = (s) => console.error(`${yellow("!")} ${s}`);
const title = (s) => console.log(`\n${bold(s)}`);
function die(s) {
  console.error(`${red("ownwing:")} ${s}`);
  process.exit(1);
}

// The words that start the setup skill in each agent. Claude Code and Codex invoke a skill by
// name; the others pick it up from a plain request.
const ASK = "Use the ownwing skill to run init: set up OwnWing on this machine.";
export const AGENTS = [
  { id: "claude", name: "Claude Code", bin: "claude", first: "/ownwing init", args: () => ["/ownwing init"] },
  { id: "codex", name: "Codex", bin: "codex", first: "$ownwing init", args: () => ["$ownwing init"] },
  { id: "cursor", name: "Cursor CLI", bin: "cursor-agent", first: ASK, args: () => [ASK] },
  { id: "gemini", name: "Gemini CLI", bin: "gemini", first: ASK, args: () => ["-i", ASK] },
  { id: "opencode", name: "OpenCode", bin: "opencode", first: ASK, args: () => ["--prompt", ASK] },
  { id: "copilot", name: "GitHub Copilot CLI", bin: "copilot", first: ASK, args: () => ["-i", ASK] },
];

export function parseArgs(argv) {
  const o = { cmd: null, dir: null, agent: null, ref: null, repo: null, url: null, yes: false, launch: true, login: false, logout: false };
  const value = (i, flag) => {
    if (argv[i + 1] === undefined || argv[i + 1].startsWith("--")) die(`${flag} needs a value`);
    return argv[i + 1];
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--dir") o.dir = value(i++, a);
    else if (a === "--agent") o.agent = value(i++, a);
    else if (a === "--ref") o.ref = value(i++, a);
    else if (a === "--repo") o.repo = value(i++, a);
    else if (a === "--url") o.url = value(i++, a);
    else if (a === "--login") o.login = true;
    else if (a === "--logout") o.logout = true;
    else if (a === "--yes" || a === "-y") o.yes = true;
    else if (a === "--no-launch") o.launch = false;
    else if (a === "--help" || a === "-h") o.cmd = "help";
    else if (a === "--version" || a === "-v") o.cmd = "version";
    else if (!a.startsWith("-") && !o.cmd) o.cmd = a;
    else die(`unknown option ${a} (npx ownwing help)`);
  }
  o.cmd ||= "help";
  return o;
}

function which(bin) {
  for (const d of (process.env.PATH || "").split(delimiter)) {
    if (!d) continue;
    try {
      accessSync(join(d, bin), constants.X_OK);
      return join(d, bin);
    } catch {}
  }
  return null;
}

const expand = (p) => resolve(p.replace(/^~(?=$|\/)/, homedir()));

export function isCheckout(d) {
  return ["ownwing", ".env.example", ".claude/skills/ownwing/SKILL.md"].every((f) => existsSync(join(d, f)));
}

function isEmptyDir(d) {
  try {
    return statSync(d).isDirectory() && readdirSync(d).length === 0;
  } catch {
    return false;
  }
}

function run(cmd, args, opts = {}) {
  const r = spawnSync(cmd, args, { stdio: "inherit", ...opts });
  return r.status === 0;
}

function quiet(cmd, args, opts = {}) {
  const r = spawnSync(cmd, args, { encoding: "utf8", ...opts });
  return r.status === 0 ? (r.stdout || "").trim() : null;
}

let rl = null;
async function ask(q, def) {
  if (!TTY) return def;
  rl ||= createInterface({ input: process.stdin, output: process.stdout });
  const a = (await rl.question(`  ${q}${def ? dim(` [${def}]`) : ""} `)).trim();
  return a || def;
}
async function confirm(q, def = true) {
  const a = await ask(`${q} ${def ? "(Y/n)" : "(y/n)"}`, "");
  return a ? /^y(es)?$/i.test(a) : def;
}
function closePrompt() {
  rl?.close();
  rl = null;
}

// What OwnWing needs; Docker can wait: the setup skill helps install it.
function requirements() {
  title("This machine");
  say(`${process.platform === "darwin" ? "macOS" : process.platform} on ${process.arch}`);
  if (!which("git")) die("git is needed: install it (apt install git, brew install git, xcode-select --install), then run this again.");
  good("git");
  if (!which("docker")) {
    warn("Docker isn't installed yet: the setup will show you how (Docker Engine on Linux, Docker Desktop on a Mac).");
    return;
  }
  const v = quiet("docker", ["compose", "version", "--short"]);
  if (!v) warn("Docker Compose v2 isn't answering (is Docker running?): the setup will help.");
  else good(`docker compose ${v}`);
  if (!which("python3")) warn("python3 is missing: backups and extensions' skills need it (the setup will say how).");
}

async function chooseDir(o) {
  if (o.dir) return expand(o.dir);
  if (isCheckout(process.cwd())) return process.cwd();
  const def = join(homedir(), "ownwing");
  const a = o.yes ? def : await ask("Where should OwnWing live?", def.replace(homedir(), "~"));
  return expand(a);
}

function fetchCode(dir, o) {
  title("OwnWing's code");
  if (isCheckout(dir)) {
    say(`already in ${dir}: bringing it up to date`);
    if (existsSync(join(dir, ".git")) && !run("git", ["-C", dir, "pull", "--ff-only", "--quiet"])) {
      warn("git pull didn't fast-forward (local changes?): going on with the code that's here.");
    }
    return;
  }
  if (existsSync(dir) && !isEmptyDir(dir)) die(`${dir} exists and isn't OwnWing: choose another folder (--dir).`);
  const repo = o.repo || REPO;
  say(`cloning ${repo}`);
  const args = ["clone", "--depth", "1", ...(o.ref ? ["--branch", o.ref] : []), repo, dir];
  if (!run("git", args)) die("the clone failed (above).");
  good(dir);
  // each commit on OwnWing's main is a release, tagged (docs/releasing.md): say which, and say so when
  // this isn't one (another copy's main, or a --ref that names a branch)
  const tag = quiet("git", ["-C", dir, "describe", "--tags", "--exact-match", "HEAD"]);
  if (tag) good(`OwnWing ${tag}`);
  else warn(`this code isn't a tagged release of ${repo}${o.ref ? ` (--ref ${o.ref})` : ""}: run it only if you trust where it comes from.`);
}

// Every agent finds the skills in the checkout: Claude Code (and Cursor, OpenCode, Copilot) in
// .claude/skills, Codex, Gemini CLI and the rest in .agents/skills (a link to the same folder).
// An extension's own skills are linked in by tools/scripts/agent/sync-agents.sh.
function attachSkills(dir) {
  const link = join(dir, ".agents", "skills");
  let ok = false;
  try {
    ok = realpathSync(link) === realpathSync(join(dir, ".claude", "skills"));
  } catch {}
  if (which("python3")) quiet(join(dir, "tools", "scripts", "agent", "sync-agents.sh"), ["--quiet"], { cwd: dir });
  if (ok) good("the ownwing skills are ready for every coding agent");
  else warn(".agents/skills doesn't lead to .claude/skills: agents other than Claude Code may not see the skills.");
}

async function chooseAgent(o) {
  if (o.agent === "none") return null;
  if (o.agent) {
    const a = AGENTS.find((x) => x.id === o.agent);
    if (!a) die(`--agent ${o.agent}: one of ${AGENTS.map((x) => x.id).join(", ")}, none`);
    if (!which(a.bin)) die(`${a.name} (${a.bin}) isn't installed here.`);
    return a;
  }
  const found = AGENTS.filter((a) => which(a.bin));
  title("Your coding agent");
  if (found.length === 0) {
    warn(`no coding agent found (${AGENTS.map((a) => a.name).join(", ")}).`);
    return null;
  }
  if (found.length === 1 || o.yes || !TTY) {
    good(found[0].name);
    return found[0];
  }
  found.forEach((a, i) => console.log(`  ${blue(i + 1)}  ${a.name}`));
  const n = Number(await ask("Which one sets OwnWing up?", "1"));
  return found[n - 1] || found[0];
}

function nextSteps(dir, agent) {
  title("Next");
  const home = dir.replace(homedir(), "~");
  if (agent) {
    console.log(`  cd ${home} && ${agent.bin}`);
    console.log(`  then type: ${bold(agent.first)}`);
  } else {
    console.log(`  Open ${home} in your coding agent and ask it to ${bold("run the ownwing skill's init")}.`);
    console.log(`  ${dim("(Claude Code: /ownwing init · Codex: $ownwing init)")}`);
  }
  console.log(dim("\n  It reads this machine, asks a few questions (the domain, which drive, which apps),"));
  console.log(dim("  then builds and starts everything and gives you the link to create your account."));
}

async function install(o) {
  console.log(`\n${bold("OwnWing")}  ${dim("your agentic private cloud")}`);
  if (process.platform === "win32") die("OwnWing runs on Linux or macOS: on Windows, run this inside WSL.");
  if (!TTY) o.yes = true;
  warn("OwnWing is an ongoing project: keep it on your home network (a tailnet from away) and don't expose its apps to the internet yet.");
  requirements();
  const dir = await chooseDir(o);
  fetchCode(dir, o);
  attachSkills(dir);
  const agent = await chooseAgent(o);
  if (agent && o.launch && TTY && (await confirm(`Start ${agent.name} now and begin the setup?`))) {
    closePrompt();
    console.log(dim(`\n  ${agent.bin} ${agent.args().map((a) => JSON.stringify(a)).join(" ")}\n`));
    const child = spawn(agent.bin, agent.args(), { cwd: dir, stdio: "inherit" });
    child.on("exit", (code) => process.exit(code ?? 0));
    child.on("error", (e) => {
      warn(`couldn't start ${agent.bin}: ${e.message}`);
      nextSteps(dir, agent);
    });
    return;
  }
  closePrompt();
  nextSteps(dir, agent);
}

async function update(o) {
  const dir = o.dir ? expand(o.dir) : [process.cwd(), join(homedir(), "ownwing")].find(isCheckout);
  if (!dir || !isCheckout(dir)) die("no OwnWing here or in ~/ownwing: --dir <folder>, or npx ownwing install.");
  if (!existsSync(join(dir, ".env"))) {
    fetchCode(dir, o);
    say("not set up yet: open your coding agent there and run /ownwing init.");
    return;
  }
  title(`Updating ${dir}`);
  say("a backup first (./ownwing backup)");
  if (!run("./ownwing", ["backup"], { cwd: dir })) die("the backup failed: nothing was updated.");
  if (!run("./ownwing", ["update"], { cwd: dir })) die("the update failed (above): ./ownwing logs <service>, or ask your agent: /ownwing fix");
}

// npx ownwing mcp: the stdio bridge to the MCP gateway (bin/mcp-bridge.mjs, docs/mcp.md)
async function mcp(o) {
  const { runMcp } = await import("./mcp-bridge.mjs");
  await runMcp(o);
}

function help() {
  console.log(`${bold("OwnWing")}: your agentic private cloud, set up by your coding agent.

  npx ownwing install     put OwnWing on this machine and start your coding agent on /ownwing init
  npx ownwing update      back up, then update the code and restart the stack
  npx ownwing mcp         a stdio MCP server for your agent: signs in to OwnWing, forwards to mcp.<domain>
  npx ownwing help

  --dir <folder>          where OwnWing lives (default ~/ownwing, or this folder if it's OwnWing)
  --agent <id>            ${AGENTS.map((a) => a.id).join(", ")}, or none (default: the one installed)
  --no-launch             don't start the agent: print what to type
  --yes                   ask nothing (the default without a terminal)
  --ref <branch|tag>      check out this branch or tag    --repo <url>   another copy of OwnWing
  mcp: --url <address>    the gateway (default: from OwnWing's .env)   --login   sign in now   --logout   forget this machine's sign-in

In your agent, inside the folder:
  /ownwing init           read the machine, ask a few questions, build and start everything
  /ownwing                what runs, and what you can do next  (Codex: $ownwing …)`);
}

const isMain = process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const o = parseArgs(process.argv.slice(2));
  const cmds = { install, update, mcp, help, version: () => console.log(PKG.version) };
  if (!cmds[o.cmd]) die(`unknown command ${o.cmd} (npx ownwing help)`);
  await cmds[o.cmd](o);
}
