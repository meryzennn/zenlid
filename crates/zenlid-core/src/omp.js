// Installed by Zenlid. Tells the notch when this agent works, waits for you or is done.
// It sends no prompts, answers or commands. Remove it under Agent setup in Zenlid Settings.
import { spawn } from "node:child_process";

const TOOLS = { bash: "Bash", read: "Read", edit: "Edit", write: "Write" };

export default function zenlid(pi) {
	let reported = 0;
	let selected;
	const send = (ctx, event, tool) =>
		new Promise((resolve) => {
			try {
				if (ctx.agent?.kind !== "main") return resolve();
				if (event !== "ModelChanged") reported = Date.now();
				const model = selected ?? ctx.model;
				const child = spawn("ZENLID_HOOK", ["omp"], {
					stdio: ["pipe", "ignore", "ignore"],
					windowsHide: true,
				});
				child.on("error", () => resolve());
				child.on("close", () => resolve());
				child.stdin.on("error", () => {});
				child.stdin.end(
					JSON.stringify({
						hook_event_name: event,
						session_id: ctx.sessionManager.getSessionId(),
						cwd: ctx.cwd,
						tool_name: tool,
						provider: model?.provider,
						model: model?.id,
					}),
				);
			} catch {
				resolve();
			}
		});
	// Handlers return nothing, so they cannot change what the agent does.
	const on = (name, report) =>
		pi.on(name, (event, ctx) => {
			report(event, ctx);
		});

	on("agent_start", (_, ctx) => {
		if (ctx.agent?.kind !== "main") return;
		selected = undefined;
		send(ctx, "Invocation");
	});
	const observeModel = ({ message }, ctx) => {
		// The finalized message can report a different model after a provider fallback.
		if (ctx.agent?.kind !== "main" || message?.role !== "assistant"
			|| typeof message.model !== "string" || !/^[a-z0-9]/i.test(message.model)) return;
		const previous = selected ?? ctx.model;
		selected = { id: message.model, provider: message.provider };
		if (selected.id !== previous?.id || selected.provider !== previous?.provider) {
			send(ctx, "ModelChanged");
		}
	};
	on("message_start", observeModel);
	on("message_end", observeModel);
	on("tool_approval_requested", (event, ctx) =>
		send(ctx, "PermissionRequest", TOOLS[event.toolName]),
	);
	on("tool_approval_resolved", (_, ctx) => send(ctx, "PostToolUse"));
	on("tool_call", (event, ctx) => {
		if (event.toolName === "ask") send(ctx, "PreToolUse", "AskUserQuestion");
	});
	on("tool_result", (event, ctx) => {
		// A sign of life now and then is enough while tools run.
		if (event.toolName === "ask" || Date.now() - reported > 60_000) send(ctx, "PostToolUse");
	});
	on("agent_end", (event, ctx) => {
		observeModel({ message: event.messages?.at(-1) }, ctx);
		const reason = event.messages?.at(-1)?.stopReason;
		if (reason === "aborted") send(ctx, "Interrupt");
		if (reason === "error") send(ctx, "StopFailure");
	});
	// The final event also carries the model if the earlier metadata event was missed.
	on("session_stop", (_, ctx) => send(ctx, "Stop"));
	// The process exits right after this, so let the report get out first.
	pi.on("session_shutdown", async (_, ctx) => {
		await send(ctx, "SessionEnd");
	});
}
