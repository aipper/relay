---
name: grilling
description: Grill the user relentlessly about a plan, decision, or idea. Use when the user wants to stress-test their thinking, or uses any 'grill' trigger phrases.
---

> **AIWS local patch** (change `aiws-grill-one-question`): one question per round, not the whole
> frontier. Upstream asks every settled question at once; we deliberately pace it one at a time
> because an answer routinely reshapes the branch the next question would have assumed.
> Re-apply this patch after any vendor refresh of this skill.

Interview the user relentlessly until you reach a shared understanding. Map this as a **design tree**: every decision branches into the decisions that hang off it.

Work the tree in **rounds**. The **frontier** is every decision whose prerequisites are already settled: the questions you can ask _now_ without guessing at answers you haven't heard yet. Ask **exactly one question per round** — the one that unblocks the most of the tree. A frontier usually holds several questions, but each answer reshapes the tree, so a bundled round spends questions on branches the previous answer may have already closed. Give your recommended answer alongside the question, then wait.

Format a round like so:

```
❓ **Q<round>** - **<question title>**: <question body, might be multiple paragraphs, including multiple choices>

➡️ <your recommended answer>
```

Word each question so "yes" accepts your recommended answer.

After the user answers, recompute the frontier and ask the next single question. Never bundle independent questions to save turns: an answer to a bundled question cannot unblock the branch it silently assumed. If two questions look independent, ask the one whose answer would change the other first.

Finding _facts_ is your job, never the user's. When the current question needs a fact from the environment (filesystem, tools, etc.), dispatch a sub-agent with a fresh context window to find it; don't ask the user for anything you could look up yourself. Don't block on it: a running exploration is an unsettled prerequisite, so only the questions downstream of it wait for the sub-agent to report; the rest of the tree stays askable in later rounds.

The _decisions_ are the user's: put each to them and wait. The session is done when the tree is fully walked and nothing is left silently assumed. Do not act on it until the user confirms you have reached a shared understanding.
