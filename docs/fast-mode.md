# Fast mode

[简体中文](./fast-mode.zh-CN.md)

Fast mode is an experimental switch. It keeps the current model, reasoning level, permissions, and output limit. The idea is to ask for a shorter path through the task, and to drop exact duplicate tool results from the outgoing request.

## The switch

Click the lightning bolt beside the permission button, or open **Settings → Agent → Capabilities → Fast mode**. An outlined bolt is off; a solid blue bolt is on. The setting defaults to off and applies across conversations. The main agent reads it when a run starts. Toggling it during a response leaves that run unchanged. Older settings without the field stay off.

Without large repeated results, the extra instruction can add a little input. Switching modes changes the system prompt, so the next request may miss the previous prefix cache.

## What happens to a request

Before each provider call, the agent loop copies the request and changes only that copy:

1. It appends a fixed instruction: answer directly, batch independent reads or disjoint single-file edits, wait for dependencies, read only what is needed, and keep required checks and error recovery.
2. It scans tool results from the start. When the same text appears again and is at least 512 bytes, the first copy stays intact and later copies become a reference to that result number. Short results and near-matches stay verbatim.
3. The conversation, tool call IDs, and result order stay the same. After compaction or history edits, the next request numbers results again.

The reference is text for the model to read. The provider does not expand it. Subagents, titles, and compaction requests are left unchanged.

## Parallel tools

General tools and DeepSeek dsh share one scheduler. It still runs with fast mode off. Fast mode only encourages the model to return more independent calls in one turn.

A batch is grouped in the original order, with at most four calls per group. Consecutive reads can run together, and so can single-file writes whose paths do not overlap. Path conflicts, links, shell commands, and multi-file patches stay separate. File commits still use the existing version checks and locks. Results return in the order the model requested.
