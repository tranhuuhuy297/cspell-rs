# Contributing

The goal: the same output as cspell 10.7.0, faster. A line that differs from cspell is a bug, unless the README lists it under "Known differences".

## Reporting

[Open an issue](https://github.com/tranhuuhuy297/cspell-rs/issues/new/choose) with the smallest configuration and text that show the problem, and the output of both programs. Words that are missing in a dictionary belong to [cspell-dicts](https://github.com/streetsidesoftware/cspell-dicts).

## Changing the code

You need [Rust](https://rustup.rs), and [Node.js](https://nodejs.org) for some of the tests.

```bash
cargo test
```

```bash
cargo clippy --all-targets -- -D warnings
```

- Behaviour of cspell goes into `tests/cases.txt`. Its expected output is recorded with the real cspell, never written by hand; the README says how.
- What only this program does (limits, permissions, the cache) is tested in `tests/own.rs`, `tests/hostile.rs` and `tests/cache.rs`.
- Reading a project must not start programs, use the network, or write outside of the project. `--allow-js` is the only exception.
- `cargo build --profile dev-fast` makes quick optimized builds.

The README has a table of the source files. For a larger change, open an issue first.

## Release

1. Set the version in `Cargo.toml` and `editors/vscode/package.json`, run `cargo build`, and describe the changes in `CHANGELOG.md`.
2. Push a tag `v<version>`. The workflow tests and builds everything and makes a draft of the release; publish it by hand.
3. Move the tag of the action to the release: `git tag -f v0 v<version> && git push -f origin v0`.
4. Publish the npm packages of that run, the ones of the systems first:

   ```bash
   gh run download <run> --pattern 'npm-*' --dir npm-packages
   ```

   ```bash
   for f in npm-packages/*/cspell-rs-{darwin,linux,win32}-*.tgz npm-packages/*/cspell-rs-[0-9]*.tgz; do npm publish "$f"; done
   ```

5. Publish the `.vsix` files of the release: `npx vsce publish --packagePath *.vsix` for the Marketplace, `npx ovsx publish *.vsix` for Open VSX.
