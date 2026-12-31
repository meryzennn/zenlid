# Data contract and recovery

[Home](../README.md) · [Privacy](PRIVASI.md) · [Test cases](PENGUJIAN.md)

All examples are synthetic fixtures. Use them for parser tests without opening a Claude account. Data from other processes must not become commands for Zenlid.

## Data profile 1.6

Sections 1–3 describe the Claude v1 adapter. Use the [cross-host contract](RISET-AGEN.md) as the internal model before deciding on wire format changes. Do not guess the provider from JSON without a validated adapter origin. For new data, distinguish the pipe message version from the configuration version. v1 messages are accepted only through the identified Claude path.

| Synthetic local input | Expected result |
| --- | --- |
| Codex, scope A, session 7, turn 3, Stop after turn 4 started | Turn 4 stays active |
| Claude, scope A, session 7 and Codex, scope A, session 7 | Two cards. The same ID across providers does not indicate the same session |
| Antigravity, child 9, parent 7, child Stop | The parent stays active |
| One bucket seen from two hosts on the same account | One meter with two display references |

For config v2, change the old tab IDs in the order list and the hidden list. Keep the first position if there are duplicates. Keep the Claude settings identity and the user preferences. Distinguish `agents.enabled` from the connection status. New providers and online lyrics search are off by default. Card duration values outside the range return to the default. Respect Windows animations when they are turned off.

## 1. Claude limits

An example of one stream line, reformatted for reading. Look for `usage_report` on the `assistant` event, separate from the text content. Do not assume that every response has this field.

```json
{
  "type": "assistant",
  "usage_report": {
    "rate_limits": {
      "limits": [
        {"kind":"session","group":"session","percent":62,"resets_at":"2026-12-27T05:30:00Z","is_active":true},
        {"kind":"weekly_all","group":"weekly","percent":41,"resets_at":"2026-12-29T00:00:00Z"},
        {"kind":"weekly_scoped","percent":12,"scope":{"model":{"display_name":"Demo"}},"resets_at":null}
      ]
    }
  }
}
```

The status line fallback, trimmed to the relevant fields.

```json
{
  "rate_limits": {
    "five_hour": {"used_percentage": 62, "resets_at": 1798349400},
    "seven_day": {"used_percentage": 41, "resets_at": 1798502400}
  }
}
```

| Source | Internal key | Time |
| --- | --- | --- |
| `session` or `five_hour` | `five_hour` | ISO 8601 with a zone from the report, Unix seconds from the status line |
| `weekly_all` or `seven_day` | `weekly_all` | Same |
| `weekly_scoped` | Kind and label of the model or surface scope | Leave empty if the source does not send it |
| Other kinds | Not shown as a known meter | Only count occurrences anonymously |

- Normalize each meter into kind, scope, decimal percentage 0–100, optional reset time, UTC observation time, source and local generation. Use `kind` for classification. Source labels are for display only. `is_active` does not replace the user's manual choice.
- Store the source precision for thresholds. The proposed compact display rounds down so that 89.9% does not appear as a critical 90%. Compute the displayed remainder as 100 minus the compact number so that they are consistent.
- Corrupt JSON, a non-number, an out-of-range value or a time without a zone does not produce a valid observation for that field. One failed meter does not cancel the others. Distinguish a missing report, `null` and an empty list.
- Merge per identical window. Do not add two sources together. Reject stale generations. Do not combine different accounts. If the source context changes, clear the active cache before accepting new data. If the account match has not been confirmed, choose one source.
- An age up to 15 minutes is normal, more than 15 minutes up to 6 hours is dimmed, more than 6 hours is empty. After the reset has passed, the proposed `checking…` display overrides the old cache. Do not announce a recovery from the local clock alone. Without a reset, show the valid percentage without a countdown.
- The notice deduplication key uses kind, scope, reset and threshold. If the reset is not yet known, hold the status during consecutive observations. Do not sound the notice on every refresh. Show the local reset in the current time zone.

**Deterministic example.** On 27 December 2026 at 11:00 WIB, the report fixture shows `5h 62%`, 1 hour 30 minutes remaining and a weekly reset on Tuesday at 07:00 WIB. If the source no longer sends the weekly meter, the age of the weekly meter keeps running.

## 2. Observation hooks

One UTF-8 JSON event message terminated by LF. The pipe name separates the user, Windows session and Claude profile. The pipe rejects remote clients. Do not send the original hook object. The fallback channel prefixed with `limits-v1:` accepts only one or two filtered 5-hour/weekly meters, not the status line content.

```json
{"v":1,"at":123456789,"event":"PermissionRequest","session_id":"demo-01","project":"sample","tool":"Bash","entrypoint":"unknown"}
```

| Field | Rule |
| --- | --- |
| `v`, `at` | Schema version 1; for Claude hooks, `at` is a raw QPC counter that is monotonic on the same machine and boot. Not Unix time; only for event ordering, not for UI durations |
| `session_id`, `event` | Must be present and not empty. The event comes from `hook_event_name` |
| `entrypoint` | Only `unknown` until a host marker is verified |
| `project` | The last folder name that passes validation, without the path. Hidden in the UI by default. Not logged. The transcript reader does not use the path from the hook |
| `agent_id`, `tool`, `notification_type` | Optional. `tool` comes from `tool_name`. Separate subagents from the parent |
| `failure` | Only the error category on `StopFailure`. Do not include raw arguments or error messages |

**Proposed limit**: at most 16 KiB per selected message. If a message exceeds the limit, send the valid minimum metadata or ignore it. Do not cut JSON in the middle of a byte. Ignore versions that are not yet recognized. The passive helper still exits 0 without output on failure.

### Sequences that must be tested

| Sequence | Result |
| --- | --- |
| UserPromptSubmit → PreToolUse → PostToolUse | Working with the same start time |
| PermissionRequest → Notification permission_prompt | One pending notification per recognizable request |
| PreToolUse AskUserQuestion → PostToolUse | Waiting, then Working. Never offers Allow for a question |
| Stop → SessionEnd → old event | Done, then removed. The old event does not revive the session |
| StopFailure → UserPromptSubmit | Failed, then Working with a new duration |
| Interrupt → Notification idle_prompt | Idle stays Idle |
| PermissionRequest with `agent_id` → parent event | Waiting on the parent card until the same agent continues the tool, sends SubagentStop, or the parent turn is canceled or replaced |
| Interrupt or new prompt → late subagent request | Ignore if the helper counter is older than the turn boundary. Parent tool activity within the same turn is not a new boundary |
| Working without events for 30 minutes | Idle. Do not apply this timeout as an approval for Waiting |

Use the receiver sequence number and the turn marker if there is one. `PermissionRequest` does not guarantee `tool_use_id`. Do not merge two requests just because the tool name is the same. If the result cannot be correlated, show `Review in Claude`. A notification does not prove that a permission was approved or denied.

## 3. JSONL and cost

```json
{"type":"assistant","timestamp":"2026-12-27T04:00:00Z","message":{"id":"msg-demo","model":"demo","usage":{"input_tokens":20,"output_tokens":4}}}
```

Store the byte offset, file identity and the remainder of an incomplete line. When reading the same ID again, subtract the previous contribution before adding the latest line. If the output in the example changes from 4 to 9, the total becomes 29 tokens. Keep one contribution when a message appears in both the parent and subagent logs. Ignore synthetic models. When a file is replaced or truncated, rebuild the affected index.

Count Today from local midnight and recount when the time zone changes. Label the 5-hour aggregation as an estimate of local activity. The range starts at the reset minus five hours if the reset is valid. Local tokens must not determine the plan percentage. Prices are calculated per category according to the units of the dated table. Do not count the cache write total together with the 5-minute and 1-hour breakdown. If all prices are missing, show `—`. If only some are known, show a partial estimate with `+`.

## 4. Configuration

Validate types, version and ranges before applying a snapshot. Keep unknown keys. The proposed limits follow the PRD: scale 100–150%, offset 0–120 DIP, Shelf 1–30, thresholds 1–100 unique and sorted, tabs unique and known. A newer configuration version is opened without being rewritten. Do not overwrite an earlier archive of a corrupt configuration.

Connect and Disconnect work on the JSON document in memory first. Use the original copy for recovery, check for changes before the atomic replacement, verify the result and keep modifications made by others. If there is a conflict, cancel the write and reload. Do not restore a whole old backup over the user's changes. An old status line may be forwarded only if the semantics of the command and output can be preserved. If not yet, let the old setting keep working.

## Review fixture

[scenarios.json](../fixtures/scenarios.json) states the product expectations after normalization. The event names and aliases there are deliberately independent of each host's format. Use it as deterministic test cases with a virtual clock. Do not send it directly to the pipe or the CLI.
