# How WacOS reads Claude and the options for Zenlid

[PRD](../PRD-Zenlid.md) · [Other agents](RISET-AGEN.md) · [Performance](PERFORMA.md)

**Conclusion for Zenlid** — separate the questions “is it working?”, “how many local tokens?” and “what is the account limit?”. WacOS gets its signals from files written by local Claude Code. This way, work from the Code tab in the desktop app can be observed if it produces matching local data. This does not guarantee access to ordinary Claude Desktop conversations.

## Parts that can be checked

The reading of the public source at [revision a3b23a4](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs) was limited to the Claude module for the notch. The mechanism may change in other versions. No WacOS code or assets are included.

| Question | Findings from the module | Impact on Zenlid |
| --- | --- | --- |
| Where is the data source? | [Lines 188–191](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L188-L191) choose `CLAUDE_CONFIG_DIR` if set, or `%USERPROFILE%\.claude` | Confirm the local profile the user chose. Do not assume all hosts share a profile |
| How does it know a session is working? | [Lines 266–310](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L266-L310) check `sessions\<pid>.json`, the `busy` status and whether the process is still alive | A file and PID alone do not prove Desktop origin, a permission request, or quota |
| How is the token count obtained? | [Lines 313–436](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L313-L436) read the JSONL project logs incrementally and handle repeated messages | The local count can be incomplete. The API-equivalent cost is only an estimate |
| How often is it updated? | The [worker](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L148-L178) sleeps about 1.5 seconds when active and 4 seconds when idle. The [update step](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L437-L505) checks a 15-second interval for file traversal | That polling does not guarantee a permission notice in under one second. The interval figures cannot be converted directly to a CPU percentage |
| Is there an official quota? | [Lines 526–550](https://github.com/renzyxreal/WacOS/blob/a3b23a4c0bf41bf5ab3d21323777216c496dc336/rust-teste/shell/src/ilha_claude.rs#L526-L550) check an optional `token-optimizer\rate-limits.json` cache that is still fresh, about 15 minutes, for the 5-hour limit | The add-on tool's cache may be empty when only Desktop is used. Do not turn a 5-hour token count into a subscription percentage |

## Proposed Zenlid data order

1. **Primary events.** Test [Claude Code hooks](https://code.claude.com/docs/en/hooks) in the Windows CLI, then [local Desktop Code](https://code.claude.com/docs/en/desktop) separately. Take the event name, session ID, time and tool type needed. Pass on only safe attributes. Passive mode does not write decisions. `PermissionRequest` triggers attention. `busy` alone is not enough.
2. **Recovery after a late start.** Test [Agent View](https://code.claude.com/docs/en/agent-view) through `claude agents --json --all` on a build that supports it, at startup or after losing events. Check the scope that is actually visible. Match the session ID and context, check the snapshot age, and do not start the CLI every second. `waiting` can ask for input other than permission. Show `Needs you` if the request type is not yet certain. Do not conclude that every Desktop session is covered.
3. **Optional local file fallback.** Only if the user chooses it and the format is tested. Watch a limited set of directories, debounce changes, read added data from the last offset, and handle rotation and truncation. If [ReadDirectoryChangesW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw) loses changes because of an overflow, resynchronize the limited file list. Do not re-read the whole history every frame. Ignore conversation text and do not write raw content to the log.
4. **Independent quota.** Test the availability of a structured report and a [status line](https://code.claude.com/docs/en/statusline) enabled by the user. Show a percentage only if the meter type, account, unit and data age are known. Without them, still show the session and duration. Do not depend on a third-party tool's cache file.

## Desktop evidence matrix

| Condition | What must be proven | If not available |
| --- | --- | --- |
| Only local Desktop Code, terminal closed | Start and end events, stable ID, notification time, whether the snapshot sees the session | `Not connected` for a host without evidence |
| Desktop and CLI working on two folders | Two parent IDs and the event order, one meter per account context | Use the label `Local` if the origin is unknown |
| Same session returned by two paths | Profile and ID match, one card and one notification | Do not merge just because the titles are the same |
| Ordinary Claude chat or a remote task | Does not create a Code card from a process name | Explain the environment limits in Settings |
| Permission appears and is then canceled in the host | The notice appears once and stops when there is evidence of cancellation | If the signal is lost, return to `Check host` |
| App closed while an agent is still running | Recovery only for sessions that are still confirmed | Hold back outdated decisions and numbers |

All rows still require Windows testing. Do this in a separate test profile. Compare the redacted output, host version and additional process cost in the [findings](temuan.md).
