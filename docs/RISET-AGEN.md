# Zenlid 1.6 research · Activity of multiple AI agents

**27 December 2026 · Public documentation research · Not yet tested on Windows 11**

[How WacOS reads local Claude sessions and the options for Zenlid](WACOS-CLAUDE.md)

**Recommendation.** Make `Agents` one page for all local sessions. Each card represents one parent job. Show the name of the app running the job, the session alias, the status and the duration. The project name appears only if the user enables it. A percentage appears only if a matching quota source is available. On the left, the music information stays in place.

An important example of this separation is Antigravity running a Claude model. That card is still named `Antigravity`. Choosing a Claude model inside another app does not prove that its quota is the same as the Claude Code account's.

## 1. What makes sense to support?

**Documented** means the publisher describes the mechanism. **Test** means that interoperability of the Windows version, account, latency or field availability is not yet proven. The labels do not state that Zenlid already works.

| Host | Start and end signals | Needs attention | Meter source researched |
| --- | --- | --- | --- |
| Claude Code CLI | `UserPromptSubmit`, `Stop`, `StopFailure`, `Interrupt` | `PermissionRequest` and recognized questions. Notification as a backup | Conditional `/usage` report or opt-in status line |
| Claude Desktop, local Code | Test the same events in a local session | Verify separately from the CLI | Match the account and plan before using the CLI meter |
| Codex CLI | `UserPromptSubmit`, `Stop`, `Interrupt`, `SessionEnd` | `PermissionRequest` for the approvals it covers | Codex App Server `account/rateLimits/read` if supported |
| Codex Desktop, local Windows agent | Hook configuration and review are available. Test events per build | Test whether specific requests reach the helper | Test that the account context matches. Do not guess from open processes |
| Antigravity App, CLI and standalone IDE | `PreInvocation`, tool activity and `Stop` with `fullyIdle` | The native hook list reviewed does not yet provide a dedicated permission request event | `agy usage --json` for the matching CLI context |
| Gemini CLI | `BeforeAgent` and `AfterAgent` | `Notification` of type `ToolPermission` | Not yet selected for this research |
| GitHub Copilot CLI | `userPromptSubmitted`, `agentStop`, `sessionEnd` | Do not infer permission from `preToolUse` | Not yet selected for this research |
| Other clients | Test portable hook support or the official event API per version | Only for explicit signals | Show status only if no meter is available |

Ordinary browser sessions, AI processes that are merely open, cloud tasks, SSH and agents running in WSL need their own evidence. Do not apply a Working label based on a process name, CPU consumption or window title. Show only supported integrations in **Agent setup**; other agents do not create cards from process detection or an SVG.

## 2. Codex CLI and Codex Desktop

### Main path for local activity

The [Codex hooks documentation](https://learn.chatgpt.com/docs/hooks) distinguishes user-level, trusted project and plugin configuration. The user path on Windows with the default location is `%USERPROFILE%\.codex\hooks.json`. If `CODEX_HOME` is set, use the active location. Inline declarations in `config.toml` also exist. One installation source per integration avoids duplicate events.

- **CLI.** The user reviews hooks through `/hooks`. A changed definition may require approval again. Show `Needs review` if there is matching evidence. Do not change approvals automatically.
- **Desktop.** The documentation mentions reviewing plugin hooks in the composer or `Settings › Hooks`. Test the plugin and the local configuration separately, and do not install both at once. The [Windows guide](https://learn.chatgpt.com/docs/windows/windows-app) distinguishes native and WSL agents. Start with native. Do not equate every desktop app conversation with a local Codex session.
- **Attribution.** The available `session_id` and `turn_id` are useful for correlation. `SessionStart.source` describes startup, resume or fork, not the sending app. If there is no trusted marker, use `Codex · Local`. Do not guess the host from the model, folder or parent process.

| Event | Zenlid interpretation | Limit |
| --- | --- | --- |
| `SessionStart` | Session recognized, not necessarily busy | A resume can come from an old session |
| `UserPromptSubmit` | Start of a turn, start the duration counter | Do not store the prompt |
| `PreToolUse` / `PostToolUse` | Activity during a turn | Keep the start time. Do not assume every tool asks for permission |
| `PermissionRequest` | `Needs review`, prioritize at the front | Answer in Codex. Do not store tool input |
| `SubagentStart` / `SubagentStop` | Child status inside the parent card | The end of a child does not end the parent |
| `Stop` | The turn reached the end of the response | Continue if there is a new turn. Does not prove that project tests succeeded |
| `Interrupt` / `SessionEnd` | `Interrupted` or remove the active session | Switching tabs does not always close a session |

**Helper output must follow the host's contract.** Codex expects JSON when `Stop` succeeds. `Interrupt` supports exiting without output. Antigravity also has JSON rules per event. Do not copy the Claude helper's empty stdout rule to every adapter. For each event, test the neutral form, the absence of extra output, that the turn does not continue and that the host dialog does not change. Do not enable an event if its neutral effect is not yet proven.

### Separate path for quota

[Codex App Server](https://learn.chatgpt.com/docs/app-server) documents the `initialize` and `initialized` handshake, reading `account/rateLimits/read` and the `account/rateLimits/updated` notification. The proposed test uses an isolated local stdio connection with the account identity the user has already chosen. Do not open a port. Do not start or continue a thread just for observation. Do not access login files or request credit redemption operations.

1. Use `rateLimitsByLimitId` when available. `rateLimits` can represent the same bucket, so the two are not added together.
2. Read `primary` and `secondary` if present. Take `windowDurationMins`, `usedPercent` and `resetsAt` in Unix seconds. `primary` is not always five hours. For example, 15 minutes and 25% become `15m 25% used`.
3. When the duration is missing, show `Usage` without an invented time label. When quota fails, keep the status and duration. Distinguish account tokens, thread tokens, context capacity, remaining credits and window usage.
4. `thread/tokenUsage/updated`, `thread/status/changed` and `turn/completed` are useful for threads that a legitimate connection actually subscribes to. Opening a new server does not prove that all other CLI or Desktop sessions are visible. Use hooks for independent sessions.
5. Measure the overhead of the server together with its child processes. Start with manual refresh. Do not keep the server alive just to show old numbers if total memory use is too high.

Compare with the [official Codex UI commands](https://learn.chatgpt.com/docs/developer-commands) available in the test build. `/status`, `/usage` and the status line can show different metrics. Match the same units and range.

## 3. Claude Code and local Desktop

Keep the features of the previous PRD. [Anthropic hooks](https://code.claude.com/docs/en/hooks) provide signals for turns, tools, failures and decision requests. Prioritize `PermissionRequest`. The `permission_prompt` notification can arrive about six seconds later and can duplicate the notice. One recognized request produces one sound.

The [SDK report](https://code.claude.com/docs/en/agent-sdk/typescript) describes an experimental `usage_report` that depends on the session and plan. The [status line](https://code.claude.com/docs/en/statusline) can lack one of the windows and needs an initial response. Both differ from the JSONL token count. Test [local Desktop](https://code.claude.com/docs/en/desktop) on its own and together with the terminal. An ordinary chat does not get a Code card just because the account is the same.

## 4. Antigravity App, CLI, and IDE

[Google's native hooks](https://antigravity.google/docs/hooks/) use camelCase field names. The workspace location `.agents/hooks.json` and the global location `~/.gemini/config/hooks.json` can be shared by several clients. Test hosts one by one. On Windows, native hook commands go through `cmd.exe`. Use only a fixed, reviewed helper definition. Do not build commands from message content.

- `conversationId` identifies the conversation. Use `rootConversationId` for the parent and child family. Do not forward `lastUserInput`, tool content, tool results, artifact locations or transcripts.
- `PreInvocation` indicates a model request. Many model calls can happen in one job. `PostInvocation` does not end the job. Do not restart the timer or move the card forward on every call.
- `Stop` with `fullyIdle=false` becomes `Background` if work remains. Do not play the Done sound. If no final confirmation follows, it expires to `Status unknown`. Do not assume a second event is guaranteed to be sent.
- If `fullyIdle=true`, check `terminationReason`. Distinguish `ERROR`, `USER_CANCELED`, execution limits and a normal end. If an error and background work coincide, keep the error marker and the Background context. Do not map the failure of one tool to the failure of the whole session.
- The `PreToolUse` hook states a plan to use a tool. It does not prove that a permission dialog appeared. Do not force a dialog so that Zenlid gets a Waiting status.

[Antigravity CLI quota](https://antigravity.google/docs/cli/commands/usage/) documents `agy usage --json` without opening the TUI. This is a better candidate to test than reading screen text. The command is not available when logged in with a Gemini API key. The actual JSON format needs to be sampled per version. Keep the model group, window type, remaining value and reset. If the number is a remaining amount, write `12 left`. Only a remaining percentage with known semantics may be converted to a used percentage. Do not divide a credit balance by a token quota.

## 5. Adding the next agent

[Agent Plugins](https://agent-plugins.org/plugin-authors/hooks) provides a portable vocabulary for clients that support it. Antigravity App also documents this option. Test the available version and events before installing. Avoid registering native and portable hooks at the same time for the same session.

[Gemini CLI](https://geminicli.com/docs/hooks/reference/) and [GitHub Copilot CLI](https://docs.github.com/en/copilot/concepts/customizations/hooks) are the next candidates. For each new host, record five separate capabilities, namely activity, parent identity, attention, quota and statistics. The support status of each capability must be able to be available, not available, not yet tested or disabled.

**Requirements for adding an adapter** include an official source that can be checked, a recorded test version, a stable session identity, proven passive hook output, disconnection without breaking other configuration, and a test that no conversation content is on the pipe or in the log. If only two capabilities are proven, release only those two capabilities.

## 6. Minimum data across hosts

| Object | Identity | Rule |
| --- | --- | --- |
| Card | Provider, local profile context and parent session ID | Use a temporary local ID for the UI. The same folder does not merge jobs |
| Turn | Card key and turn ID, or the receiver generation if not available | An old signal must not close a new turn. Flag a conflict if the order cannot be determined |
| Child | Card key and child ID | Do not create extra cards by default |
| Attention | Turn key and a request that can be correlated | FIFO priority across providers. If the identity is ambiguous, direct the user to the host |
| Meter | Provider, account context, bucket, scope and window | Cache at account level. Two cards use one meter without doubling the cost |
| Origin | CLI, Desktop, App, IDE or Unknown | Display metadata. A different origin alone is not enough to split the same session |

**Decision case.** Two different projects in Codex CLI and Desktop must appear as two cards if their parent sessions differ. If one and the same session is visible from both hosts in a verified profile context, show one card. If the evidence for merging sessions is ambiguous, do not combine private data, do not duplicate the sound of events that can be proven identical, and show the origin as uncertain.

## 7. Suggested validation order

1. Use synthetic events for three agents to prove card switching, interruption and privacy without an account.
2. Test Claude Code and Codex CLI in two native Windows sessions. Prove that passive hooks do not touch prompt content and do not change decisions.
3. Add each Desktop separately. Record when events can be received but the origin cannot be distinguished.
4. Test Antigravity App, CLI and IDE separately, then together. Prioritize Background cases and chained sessions.
5. Test each provider's quota independently, followed by total memory and CPU consumption. Do not treat a meter failure as a reason to turn off activity cards.
6. Once there is evidence, choose Gemini CLI, Copilot CLI or a portable client based on daily needs. Adding a host does not change the basic layout.
