# Contributing

Thanks for helping with Slab! Fixes, tests and better docs are all welcome, whether you work by hand or with an AI coding tool.

## Find something to do

- [Good first issues](https://github.com/Sanjays2402/slab/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) are small and well described.
- [Help wanted](https://github.com/Sanjays2402/slab/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22) lists everything that is open for contributors.

Leave a comment before you start, so two people don't fix the same thing. For a bigger change, please open an issue first.

## Set up and check

```bash
git clone https://github.com/Sanjays2402/slab.git
cd slab
pnpm install
pnpm check
pnpm test
cd src-tauri && cargo fmt --check && cargo clippy --lib -- -D warnings && cargo test --lib
```

You only need the Rust commands for changes to Rust code. [AGENTS.md](AGENTS.md) explains where things are and which rules matter in this project.

## Open a pull request

1. Fix one thing at a time and keep the change small.
2. For a bug, add a test that fails without your fix.
3. Run the checks above. They also run by themselves on every pull request.
4. Say what was wrong, what you changed and what you tested. Link the issue, for example `Fixes #1`.

If you used an AI tool, that's fine. Please read and test the result yourself first.

Your first pull request may wait a moment until its checks are approved. GitHub does that for new contributors.

By contributing, you agree that your work is shared under this project's [license](LICENSE). Please also follow the [code of conduct](CODE_OF_CONDUCT.md).
