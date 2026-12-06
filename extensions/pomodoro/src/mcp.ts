import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { ResourceTemplate } from "@modelcontextprotocol/sdk/server/mcp.js";
import { ToolError, createMcpHandler, contextOf, ownwingTool, parseResourceUri, resourceUri, Subscriptions, type AgentContext } from "@ownwing/sdk/mcp";
import { z } from "zod";
import type { Config } from "./config.js";
import { Pomodoro, PomodoroError, checkTask, type Change } from "./pomodoro.js";
import type { Task } from "./storage.js";
import { leftAt, nextPhase, type Op, type Phase, type Status } from "./timer.js";

/**
 * Pomodoro's MCP server, for coding agents (tools/agent/design/mcp.md § 5; manifest `mcp`). The OwnWing MCP
 * gateway calls it with a token it traded OwnWing ID for (this app's audience, the person's roles, `access`
 * read or write, `act` the agent); `@ownwing/sdk/mcp` checks it and shapes the tools. Tools are plain
 * (`status`, `start`, `add_task`…); the gateway shows them as `pomodoro_status`, … They call the same
 * service layer as the screens (src/pomodoro.ts), so an agent starting a round shows on every device.
 */

const APP = "pomodoro";
const ROLE = "use";

type ShownTask = { id: string; title: string; estimate: number; done: number; completed: boolean; notes: string; current: boolean; uri: string };
type Status_ = { phase: Phase; status: Status; remainingSeconds: number; totalSeconds: number; endsAt: string | null; round: number; longEvery: number; next: Phase; currentTask: ShownTask | null; today: { pomodoros: number; goal: number } };

const TASK = z.object({ id: z.string(), title: z.string(), estimate: z.number(), done: z.number(), completed: z.boolean(), notes: z.string(), current: z.boolean(), uri: z.string() });
const STATUS = {
  phase: z.enum(["focus", "short", "long"]),
  status: z.enum(["idle", "running", "paused"]),
  remainingSeconds: z.number(),
  totalSeconds: z.number(),
  endsAt: z.string().nullable(),
  round: z.number(),
  longEvery: z.number(),
  next: z.enum(["focus", "short", "long"]),
  currentTask: TASK.nullable(),
  today: z.object({ pomodoros: z.number(), goal: z.number() }),
};

const show = (t: Task, currentId: string | null): ShownTask => ({ id: t.id, title: t.title, estimate: t.estimate, done: t.done, completed: t.completed, notes: t.notes, current: t.id === currentId, uri: resourceUri(APP, "task", t.id) });

function usrOf(ctx: AgentContext): string {
  if (!ctx.usr) throw new ToolError("forbidden", "Pomodoro needs the person's username.");
  return ctx.usr;
}

/** The timer as an agent reads it. */
function statusOf(pomodoro: Pomodoro, usr: string): Status_ {
  const s = pomodoro.state(usr, "UTC");
  const t = s.timer;
  return {
    phase: t.phase,
    status: t.status,
    remainingSeconds: Math.ceil(leftAt(t, s.now) / 1000),
    totalSeconds: Math.round(t.total / 1000),
    endsAt: t.endsAt === null ? null : new Date(t.endsAt).toISOString(),
    round: t.round,
    longEvery: s.settings.longEvery,
    next: nextPhase(t, s.settings),
    currentTask: s.currentTask ? show(s.currentTask, t.taskId) : null,
    today: { pomodoros: s.today.pomodoros, goal: s.today.goal },
  };
}

/** The service's refusals as the tools' error codes. */
function run<T>(fn: () => T): T {
  try {
    return fn();
  } catch (e) {
    if (e instanceof PomodoroError) {
      if (e.code === "not_found") throw new ToolError("not_found", "No such task.");
      if (e.code === "full") throw new ToolError("invalid_arguments", "That's as many tasks as Pomodoro keeps; clear the completed ones first.");
      throw new ToolError("invalid_arguments", "That isn't a valid value.");
    }
    throw e;
  }
}

/**
 * The endpoint at the manifest's `mcp.path` and the hook that tells watching agents a task changed.
 * `notify` goes in the service's `onChange`.
 */
export function createPomodoroMcp(config: Config, pomodoro: Pomodoro) {
  const subscriptions = new Subscriptions();
  const { publicKey, issuer, clientId } = config.signIn;

  const build = (): McpServer => {
    const server = new McpServer(
      { name: "pomodoro", version: "0.1.0" },
      { instructions: "Pomodoro: the person's focus timer (focus rounds and breaks) and the tasks they focus on. Every change shows at once on their devices." },
    );
    const tool = <In extends Record<string, unknown>, Out extends Record<string, unknown>>(def: Parameters<typeof ownwingTool<In, Out>>[1]) => ownwingTool(server, { role: ROLE, ...def });

    tool<Record<string, never>, Status_>({
      name: "status",
      title: "Timer status",
      description: "The timer now: the phase (focus, short or long break), whether it runs, the time left, the round, what comes next, the current task and today's pomodoros against the goal.",
      access: "read",
      inputSchema: {},
      outputSchema: STATUS,
      run: (_a, ctx) => statusOf(pomodoro, usrOf(ctx)),
    });

    const timerTool = (name: "start" | "pause" | "resume" | "skip" | "reset", title: string, description: string) =>
      tool<Record<string, never>, Status_>({
        name,
        title,
        description,
        access: "write",
        idempotent: name !== "skip",
        inputSchema: {},
        outputSchema: STATUS,
        run: (_a, ctx) => {
          const usr = usrOf(ctx);
          run(() => pomodoro.timer(usr, { op: name } as Op));
          return statusOf(pomodoro, usr);
        },
      });
    timerTool("start", "Start the timer", "Start the current phase (or resume it when paused).");
    timerTool("pause", "Pause the timer", "Pause the running phase; it keeps the time left.");
    timerTool("resume", "Resume the timer", "Resume a paused phase.");
    timerTool("skip", "Skip to the next phase", "End this phase now and go to the next (a skipped focus round isn't counted as a pomodoro).");
    timerTool("reset", "Reset the timer", "Back to the start of this phase, stopped.");

    tool<{ minutes?: number }, Status_>({
      name: "extend",
      title: "Add time",
      description: "Add minutes to the current phase (default 5).",
      access: "write",
      inputSchema: { minutes: z.number().int().min(1).max(15).optional().describe("1 to 15 minutes (default 5)") },
      outputSchema: STATUS,
      run: ({ minutes }, ctx) => {
        const usr = usrOf(ctx);
        run(() => pomodoro.timer(usr, { op: "extend", minutes: minutes ?? 5 }));
        return statusOf(pomodoro, usr);
      },
    });

    tool<{ completed?: boolean }, { tasks: ShownTask[] }>({
      name: "list_tasks",
      title: "List tasks",
      description: "The person's tasks, the open ones first, each with its pomodoros done and estimated and whether it is the current one.",
      access: "read",
      inputSchema: { completed: z.boolean().optional().describe("true: the completed ones as well (default: open ones only)") },
      outputSchema: { tasks: z.array(TASK) },
      run: ({ completed }, ctx) => {
        const s = pomodoro.state(usrOf(ctx), "UTC");
        return { tasks: s.tasks.filter((t) => completed || !t.completed).map((t) => show(t, s.timer.taskId)) };
      },
    });

    tool<{ title: string; estimate?: number; notes?: string; current?: boolean }, { task: ShownTask }>({
      name: "add_task",
      title: "Add a task",
      description: "Add a task to focus on, with how many pomodoros it should take; `current` makes it the one the timer works on.",
      access: "write",
      inputSchema: {
        title: z.string().min(1).max(200),
        estimate: z.number().int().min(1).max(20).optional().describe("Pomodoros it should take (default 1)"),
        notes: z.string().max(2000).optional(),
        current: z.boolean().optional().describe("Make it the current task"),
      },
      outputSchema: { task: TASK },
      targets: (_a, r) => [r.task.uri],
      run: (args, ctx) => {
        const input = checkTask(args, false);
        if (!input?.title) throw new ToolError("invalid_arguments", "Give it a title.");
        const { data, task } = run(() => pomodoro.addTask(usrOf(ctx), { title: input.title!, estimate: input.estimate, notes: input.notes, current: args.current === true }));
        return { task: show(task, data.timer.taskId) };
      },
    });

    tool<{ id: string; completed?: boolean }, { task: ShownTask }>({
      name: "complete_task",
      title: "Complete a task",
      description: "Mark a task done (or open again with `completed: false`), by its id from list_tasks.",
      access: "write",
      idempotent: true,
      inputSchema: { id: z.string().max(64), completed: z.boolean().optional().describe("false: open it again (default true)") },
      outputSchema: { task: TASK },
      targets: ({ id }) => [resourceUri(APP, "task", id)],
      run: ({ id, completed }, ctx) => {
        const data = run(() => pomodoro.updateTask(usrOf(ctx), id, { completed: completed ?? true }));
        return { task: show(data.tasks.find((t) => t.id === id)!, data.timer.taskId) };
      },
    });

    // ownwing://pomodoro/task/<id>: one task, as JSON
    server.registerResource(
      "task",
      new ResourceTemplate(`ownwing://${APP}/task/{id}`, { list: undefined }),
      { title: "A task", description: "One task, by id: its title, notes and pomodoros done and estimated.", mimeType: "application/json" },
      (uri, _vars, extra) => {
        const ctx = contextOf(extra);
        const parsed = parseResourceUri(uri.href, APP);
        const usr = usrOf(ctx);
        const task = parsed?.kind === "task" ? pomodoro.task(usr, parsed.id) : null;
        if (!task) throw new ToolError("not_found", "No such task.");
        return { contents: [{ uri: uri.href, mimeType: "application/json", text: JSON.stringify(show(task, pomodoro.load(usr).timer.taskId)) }] };
      },
    );
    return server;
  };

  const handler = createMcpHandler({
    publicKey: publicKey!,
    issuer,
    audience: clientId,
    create: build,
    subscriptions,
    canSee: (ctx, uri) => {
      const parsed = parseResourceUri(uri, APP);
      return !!parsed && parsed.kind === "task" && !!ctx.usr && pomodoro.task(ctx.usr, parsed.id) !== null;
    },
  });

  return {
    handle: handler.handle,
    close: handler.close,
    subscriptions,
    /** The service's `onChange`: tell the agents watching this task. */
    notify: (change: Change) => {
      if (!change.task) return;
      const uri = resourceUri(APP, "task", change.task.id);
      const op = change.task.op;
      void subscriptions.publish(uri, { usr: change.usr }).then(() => (op === "delete" ? subscriptions.gone(uri) : undefined));
    },
  };
}
