// Installed by Zenlid. Tells the notch when this agent works, waits for you or is done.
// It sends no prompts, answers or commands. Remove it under Agent setup in Zenlid Settings.
import { spawn } from "node:child_process";

const TOOLS = { bash: "Bash", shell: "Bash", read: "Read", edit: "Edit", write: "Write" };
// OpenCode never says that a session was left, so a finished one leaves the notch by itself.
const LINGER = 10 * 60_000;
// Requests that a rule answers are gone again right away.
const SETTLE = 400;

// Turns normalized events into reports. `find` returns a session with its parent, if known.
function reporter(cwd, find) {
	const sessions = new Map();
	let queue = Promise.resolve();

	const run = (payload) =>
		new Promise((resolve) => {
			try {
				const child = spawn("ZENLID_HOOK", ["opencode"], {
					stdio: ["pipe", "ignore", "ignore"],
					windowsHide: true,
				});
				child.on("error", () => resolve());
				child.on("close", () => resolve());
				child.stdin.on("error", () => {});
				child.stdin.end(JSON.stringify(payload));
			} catch {
				resolve();
			}
		});
	// One at a time, because the notch orders events by when their helper starts.
	const send = (event, session, tool) => {
		session.reported = Date.now();
		const child = session.root !== session.id;
		queue = queue.then(() =>
			run({
				hook_event_name: event,
				session_id: session.root,
				agent_id: child ? session.id : undefined,
				cwd,
				tool_name: tool,
				model: child ? undefined : session.model,
			}),
		);
		return queue;
	};

	const known = (id) => {
		let session = sessions.get(id);
		if (!session) {
			session = { id, root: undefined, busy: false, asked: new Map(), reported: 0 };
			sessions.set(id, session);
		}
		return session;
	};
	const resolveRoot = async (session) => {
		let id = session.id;
		for (let depth = 0; depth < 16; depth++) {
			const parent = sessions.get(id)?.parent ?? (await find(id).catch(() => undefined))?.parentID;
			if (!parent) break;
			id = parent;
		}
		session.root = id;
	};
	// Events of one session stay in order even while its parent is looked up.
	let turn = Promise.resolve();
	const later = (id, work) => {
		turn = turn
			.then(async () => {
				const session = known(id);
				if (session.root === undefined) await resolveRoot(session);
				await work(session);
			})
			.catch(() => {});
	};
	const forget = (session) => {
		clearTimeout(session.linger);
		for (const wait of session.asked.values()) clearTimeout(wait);
		sessions.delete(session.id);
	};
	const end = (event) => (session) => {
		for (const wait of session.asked.values()) clearTimeout(wait);
		session.asked.clear();
		if (!session.busy) return;
		session.busy = false;
		if (session.root !== session.id) {
			send("SubagentStop", session);
			return;
		}
		send(event, session);
		session.linger = setTimeout(() => {
			send("SessionEnd", session);
			forget(session);
		}, LINGER);
		session.linger.unref?.();
	};

	return {
		created: (id, parent) => {
			if (id && parent) known(id).parent = parent;
		},
		model: (id, model) => {
			if (id && typeof model === "string") known(id).model = model;
		},
		busy: (id) =>
			later(id, (session) => {
				if (!session.busy) {
					session.busy = true;
					clearTimeout(session.linger);
					if (session.root === session.id) send("Invocation", session);
				} else if (Date.now() - session.reported > 60_000 && !session.asked.size) {
					// A sign of life now and then is enough.
					send("PostToolUse", session);
				}
			}),
		ask: (id, request, tool) =>
			later(id, (session) => {
				const wait = setTimeout(() => {
					if (tool === "AskUserQuestion") send("PreToolUse", session, tool);
					else send("PermissionRequest", session, TOOLS[tool]);
				}, SETTLE);
				session.asked.set(request, wait);
			}),
		answer: (id, request) =>
			later(id, (session) => {
				clearTimeout(session.asked.get(request));
				if (session.asked.delete(request) && !session.asked.size) send("PostToolUse", session);
			}),
		done: (id) => later(id, end("Stop")),
		failed: (id) => later(id, end("StopFailure")),
		stopped: (id) => later(id, end("Interrupt")),
		removed: (id) =>
			later(id, (session) => {
				if (session.root === session.id) send("SessionEnd", session);
				forget(session);
			}),
		close: async () => {
			await turn;
			for (const session of [...sessions.values()]) {
				if (session.root === session.id && session.reported) send("SessionEnd", session);
				forget(session);
			}
			await queue;
		},
	};
}

// OpenCode 1.
async function server({ client, directory }) {
	const to = reporter(directory, async (id) => (await client.session.get({ path: { id } })).data);
	const events = {
		"session.created": (p) => to.created(p.info?.id, p.info?.parentID),
		"message.updated": ({ info }) =>
			info?.sessionID && to.model(info.sessionID, info.modelID ?? info.model?.modelID),
		"session.status": (p) =>
			p.status?.type === "idle" ? to.done(p.sessionID) : to.busy(p.sessionID),
		"session.idle": (p) => to.done(p.sessionID),
		"session.error": (p) => {
			if (!p.sessionID) return;
			if (p.error?.name === "MessageAbortedError") to.stopped(p.sessionID);
			else to.failed(p.sessionID);
		},
		"session.deleted": (p) => to.removed(p.info?.id),
		"permission.asked": (p) => to.ask(p.sessionID, p.id, p.permission),
		"permission.replied": (p) => to.answer(p.sessionID, p.requestID ?? p.permissionID),
		"question.asked": (p) => to.ask(p.sessionID, p.id, "AskUserQuestion"),
		"question.replied": (p) => to.answer(p.sessionID, p.requestID),
		"question.rejected": (p) => to.answer(p.sessionID, p.requestID),
	};
	return {
		// Returns nothing, so it cannot change what the agent does.
		event: async ({ event }) => {
			events[event.type]?.(event.properties ?? {});
		},
		dispose: () => to.close(),
	};
}

// OpenCode 2.
function setup(ctx) {
	if (typeof ctx?.event?.subscribe !== "function") return;
	const here = ctx.location?.directory;
	const to = reporter(here, (id) => ctx.session.get({ sessionID: id }));
	// Every open folder has its own copy of this plugin, and all of them hear everything.
	// Some events do not name their folder, so the session has to.
	const owned = new Map();
	const isOurs = async (event, id) => {
		if (event.location) return event.location.directory === here;
		if (!owned.has(id)) {
			const session = await ctx.session.get({ sessionID: id }).catch(() => undefined);
			if (!session) return false;
			const ours = session.location?.directory === here;
			owned.set(id, ours);
			if (ours) to.model(id, session.model?.id);
		}
		return owned.get(id);
	};
	const events = {
		"session.created": (d) => to.created(d.sessionID, d.parentID),
		"session.model.selected": (d) => to.model(d.sessionID, d.model?.id),
		"session.step.started": (d) => {
			to.model(d.sessionID, d.model?.id);
			to.busy(d.sessionID);
		},
		"session.execution.started": (d) => to.busy(d.sessionID),
		"session.execution.succeeded": (d) => to.done(d.sessionID),
		"session.execution.failed": (d) => to.failed(d.sessionID),
		"session.execution.interrupted": (d) => to.stopped(d.sessionID),
		"session.deleted": (d) => to.removed(d.sessionID),
		"permission.asked": (d) => to.ask(d.sessionID, d.id, d.action),
		"permission.replied": (d) => to.answer(d.sessionID, d.requestID),
		"form.created": ({ form }) =>
			form?.sessionID?.startsWith("ses") && to.ask(form.sessionID, form.id, "AskUserQuestion"),
		"form.replied": (d) => to.answer(d.sessionID, d.id),
		"form.cancelled": (d) => to.answer(d.sessionID, d.id),
	};
	const stop = new AbortController();
	(async () => {
		for await (const event of ctx.event.subscribe({ signal: stop.signal })) {
			const report = events[event.type];
			const data = event.data ?? {};
			if (!report || !(await isOurs(event, data.sessionID ?? data.form?.sessionID))) continue;
			report(data);
			if (event.type === "session.deleted") owned.delete(data.sessionID);
		}
	})().catch(() => {});
	return async () => {
		stop.abort();
		await to.close();
	};
}

export default { id: "zenlid", server, setup };
