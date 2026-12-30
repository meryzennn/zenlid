// Installed by Zenlid. Tells the notch when this agent works, waits for you or is done.
// It sends no prompts, answers or commands. Remove it under Agent setup in Zenlid Settings.
import { spawn } from "node:child_process";

export default function zenlid(pi) {
	let reported = 0;
	let outcome = "Stop";
	let queue = Promise.resolve();
	const run = (payload) =>
		new Promise((resolve) => {
			try {
				const child = spawn("ZENLID_HOOK", ["pi"], {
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
	const send = (ctx, event, tool) => {
		reported = Date.now();
		// Read now: the context is no longer valid once its session is replaced.
		const payload = {
			hook_event_name: event,
			session_id: ctx.sessionManager.getSessionId(),
			cwd: ctx.cwd,
			tool_name: tool,
			model: ctx.model?.id,
		};
		queue = queue.then(() => run(payload));
		return queue;
	};
	// Handlers return nothing, so they cannot change what the agent does.
	const on = (name, report) =>
		pi.on(name, (event, ctx) => {
			report(event, ctx);
		});

	on("agent_start", (_, ctx) => {
		outcome = "Stop";
		send(ctx, "Invocation");
	});
	on("agent_end", (event) => {
		const reason = event.messages?.findLast?.((m) => m.role === "assistant")?.stopReason;
		outcome = reason === "aborted" ? "Interrupt" : reason === "error" ? "StopFailure" : "Stop";
	});
	// A retry or a queued message can still follow the end of a run, but not this.
	on("agent_settled", (_, ctx) => send(ctx, outcome));
	on("ui_prompt_start", (_, ctx) => send(ctx, "PreToolUse", "AskUserQuestion"));
	on("ui_prompt_end", (_, ctx) => send(ctx, "PostToolUse"));
	on("tool_execution_end", (_, ctx) => {
		// A sign of life now and then is enough.
		if (Date.now() - reported > 60_000) send(ctx, "PostToolUse");
	});
	// The process exits right after this, so let the report get out first.
	pi.on("session_shutdown", async (_, ctx) => {
		await send(ctx, "SessionEnd");
	});
}
