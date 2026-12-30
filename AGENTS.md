# AGENTS.md

Instructions for AI coding agents, and a quick start for people.

An offline PDF app for macOS, Windows and Linux: a Rust core with Tauri, and a Svelte 5 and TypeScript interface.

## Set up and check

You need stable Rust, Node 22.12 or newer, pnpm 9 or newer and the [Tauri system packages](https://tauri.app/start/prerequisites/).

```bash
pnpm install
pnpm tauri dev            # run the app
```

For changes to the interface:

```bash
pnpm check
pnpm test
pnpm exec playwright install chromium   # once
pnpm test:e2e
```

For changes to Rust code:

```bash
cd src-tauri
cargo fmt --check
cargo clippy --lib -- -D warnings
cargo test --lib
cargo test --test pdf_regressions
```

The first Rust build takes a while. While you work, run only the tests you need, such as `cargo test --lib pdf::merge`.

## Where things are

- `src-tauri/src/pdf/`: one file for each PDF feature, with its tests at the bottom
- `src-tauri/src/lib.rs`: the commands the interface can call
- `src-tauri/src/bin/slab.rs`: the command-line tool
- `src-tauri/src/pdf/test_fixtures.rs`: helpers that create test PDFs
- `src-tauri/tests/pdf_regressions.rs`: end-to-end PDF tests
- `src/lib/`: the interface, with its panels in `src/lib/panels/`
- `src/lib/i18n/`: translations
- `tests/e2e/`: browser tests

## Rules for this project

- PDF tools work fully offline. Never add tracking, or a network request the user didn't ask for.
- Never change the original file. Write the result to a new one.
- PDFs come from many tools. Page size, rotation and resources can be inherited from a parent, a value can be a reference instead of the value itself, and pages can share content. Helpers in `geometry.rs`, `overlay.rs` and `split.rs` already handle much of this.
- Treat PDFs as untrusted. A broken file must give an error, not a crash.
- When something is removed for privacy, it must be gone from the saved file, not only hidden. Test the saved file.
- Create test PDFs in code. Don't commit real documents.
- New text in the interface goes in `src/lib/i18n/en.json`.
- Report security problems as described in [SECURITY.md](SECURITY.md), not in a public issue.

## Pull requests

- Use conventional commit messages, such as `fix:` or `feat:`.
- Fix one issue per pull request, and keep the change small.
- Start with a test that fails, then fix the code. The test should pass afterwards.
- Run every check above and say in the pull request what you ran and what happened. If something fails, say so.
- Link the issue, for example `Fixes #1`, and explain in plain words what was wrong and why the change fixes it.
- Don't reformat code you didn't change, add dependencies without a reason, or weaken a test to make it pass.
- Never commit keys, tokens or personal data. Use made-up values in tests.

Good places to start: [issues labelled `agent-friendly`](https://github.com/Sanjays2402/slab/issues?q=is%3Aissue+is%3Aopen+label%3Aagent-friendly). Each one says when the work counts as done.
