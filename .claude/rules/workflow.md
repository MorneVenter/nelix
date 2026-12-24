# Workflow

- Look for the task in `ROADMAP.md` first. Its decision table settles many design questions; follow the answers there. If the task contradicts one, say so before building.
- Keep a change to one purpose. Put refactoring and behavior changes in separate commits, and don't reformat or tidy code you aren't otherwise changing.
- Search for an existing helper before writing one. `nelix-stdx` has path, environment and rope helpers, `nelix-core` has text and selection logic.
- When fixing a bug, first write a test that fails because of it, then fix the cause, not the symptom.
- Report what you ran and what failed. Don't call something tested if you only compiled it.
- Never weaken, skip or delete a test to make it pass. If its expectation is wrong, explain why in the commit.
- Nelix is independent of Helix. Mention Helix only for credit, licensing, the `helix` theme and migration help, and never use its name for new code, paths or environment variables. Bring over upstream fixes with the `port-from-helix` skill.
