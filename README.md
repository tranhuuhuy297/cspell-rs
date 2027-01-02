# cspell-rs

A spell checker CLI in Rust that reads your existing `cspell.json` and prints the same output as [cspell](https://github.com/streetsidesoftware/cspell) 10.7.0. One binary, no Node.js. It is also a language server, with an [extension for VS Code](https://marketplace.visualstudio.com/items?itemName=tranhuuhuy297.cspell-rs).

This is an independent project, not made or endorsed by the authors of cspell.

## Install

Download the program for your system, unpack it and put it in a folder of your `PATH`:

| | | |
| --- | --- | --- |
| macOS | [Apple Silicon](https://github.com/tranhuuhuy297/cspell-rs/releases/latest/download/cspell-rs-aarch64-apple-darwin.tar.gz) | [Intel](https://github.com/tranhuuhuy297/cspell-rs/releases/latest/download/cspell-rs-x86_64-apple-darwin.tar.gz) |
| Linux | [x64](https://github.com/tranhuuhuy297/cspell-rs/releases/latest/download/cspell-rs-x86_64-unknown-linux-musl.tar.gz) | [ARM64](https://github.com/tranhuuhuy297/cspell-rs/releases/latest/download/cspell-rs-aarch64-unknown-linux-musl.tar.gz) |
| Windows | [x64](https://github.com/tranhuuhuy297/cspell-rs/releases/latest/download/cspell-rs-x86_64-pc-windows-msvc.zip) | [ARM64](https://github.com/tranhuuhuy297/cspell-rs/releases/latest/download/cspell-rs-aarch64-pc-windows-msvc.zip) |

Then, in your project:

```bash
cspell-rs .
```

The programs are not signed, so macOS and Windows may block a file downloaded with a browser. Compare it with [SHA256SUMS](https://github.com/tranhuuhuy297/cspell-rs/releases/latest/download/SHA256SUMS), then allow it on macOS with `xattr -d com.apple.quarantine cspell-rs`.

To build it yourself, with [Rust](https://rustup.rs) installed:

```bash
git clone https://github.com/tranhuuhuy297/cspell-rs.git && cd cspell-rs
```

```bash
cargo build --release
```

```bash
./target/release/cspell-rs .
```

## Commands

Exit codes, messages and options follow cspell; see `cspell-rs --help`. All of its commands are there:

| Command | |
| --- | --- |
| `cspell-rs [lint] .` | Check files |
| `cspell-rs trace <words>` | Show which dictionaries know a word |
| `cspell-rs suggestions <words>` | Show close words |
| `cspell-rs check <files>` | Show whole files with the wrong words in color, or as JSON |
| `cspell-rs dictionaries` | List the dictionaries |
| `cspell-rs init` | Write a configuration file, or change one and keep its layout and comments |
| `cspell-rs link` | Import configuration files for all projects of the user |
| `cspell-rs lsp` | Language server |

## Configuration in JavaScript

`cspell.config.js`, `.mjs`, `.cjs` and `.ts` files are read without running them: a small interpreter inside of the program evaluates them. It knows the usual ways to put a configuration together (imports of own files, spread, `defineConfig`, `map`, `readFileSync`, ...), but cannot write files, start programs or use the network.

A file that needs more is refused with a message. If you trust the project, let Node.js run it:

```bash
cspell-rs --allow-js .
```

Reporters of the project (`--reporter ./my-reporter.mjs`, or `reporters` in the configuration) are programs too, and need the same option. They get the same events as from cspell. cspell itself runs both without asking.

## In CI

On GitHub, for runners with Linux, macOS or Windows:

```yaml
- uses: actions/checkout@v7
- uses: tranhuuhuy297/cspell-rs@v0
```

The step downloads the released program, compares it with `SHA256SUMS`, checks all files and marks unknown words in the pull request. Files and options go into `args`; later steps can start `cspell-rs` themselves:

```yaml
- uses: tranhuuhuy297/cspell-rs@v0
  with:
    args: "**/*.md --show-suggestions"
```

`v0` moves with each release. To stay at one version, use the full commit SHA instead of `v0`.

Elsewhere, keep results between runs; only changed files are checked again:

```bash
cspell-rs --cache --cache-location .cache/cspell --no-progress .
```

Write the report of `@cspell/cspell-json-reporter`, which is built in:

```bash
cspell-rs --reporter @cspell/cspell-json-reporter . > .report.json
```

For the usual text and a report in one run, list both in the configuration and give the report a file:

```json
{ "reporters": ["default", ["@cspell/cspell-json-reporter", { "outFile": ".report.json" }]] }
```

The names start with a period because later runs would check the report too, as in cspell.

Check a text from another program; the name decides the file type and the overrides:

```bash
git show HEAD:docs/a.md | cspell-rs stdin://docs/a.md
```

`stdin` without a name and `file://<path>` work too.

The cache is used while the file, the options, the program, the configuration files and the custom dictionaries stay the same. `--cache-strategy metadata` compares size and time instead of the content, which suits a local folder but not a fresh checkout. The file is not shared with cspell: each program replaces the cache of the other.

## VS Code

Install [cspell-rs from the Marketplace](https://marketplace.visualstudio.com/items?itemName=tranhuuhuy297.cspell-rs); the program is inside:

```bash
code --install-extension tranhuuhuy297.cspell-rs
```

For editors without the Marketplace, the [latest release](https://github.com/tranhuuhuy297/cspell-rs/releases/latest) has a `.vsix` file for each system.

To build the file yourself:

```bash
cd editors/vscode && npm install && npm run package
```

Settings and features are in [editors/vscode/README.md](editors/vscode/README.md).

## Other editors

Install the program first, so that the editor finds `cspell-rs` in the `PATH`. Files are selected as by `cspell` without arguments: `files`, `ignorePaths` and `useGitignore` apply, relative to the folder of the project.

### Neovim

For Neovim 0.11 or newer, in `init.lua`:

```lua
vim.lsp.config('cspell_rs', {
  cmd = { 'cspell-rs', 'lsp' },
  root_markers = { '.git', 'cspell.json' },
})
vim.lsp.enable('cspell_rs')
vim.diagnostic.config({ virtual_text = true })
```

It checks all file types. `gra` on a word shows the quick fixes: close words, and adding the word to the configuration. The last line shows the messages next to the text. On Linux, Neovim only notices changes of `cspell.json` that are saved in Neovim.

### Helix

In `languages.toml`, next to `config.toml`:

```toml
[language-server.cspell-rs]
command = "cspell-rs"
args = ["lsp"]

[[language]]
name = "markdown"
language-servers = ["marksman", "markdown-oxide", "cspell-rs"]

[[language]]
name = "typescript"
language-servers = ["typescript-language-server", "cspell-rs"]
```

Every language needs its own entry. The list replaces the one of Helix, so repeat the servers that `hx --health <language>` shows. `Space` `a` on a word shows the quick fixes. Helix only notices changes of `cspell.json` that are saved in Helix; after others, use `:lsp-restart`.

### Zed

Zed starts language servers only through extensions. A small one is in this repository, not in the list of Zed yet. With [Rust](https://rustup.rs) installed, clone the repository, run `zed: install dev extension` from the command palette and choose the folder `editors/zed`.

It checks the languages listed in [extension.toml](editors/zed/extension.toml).

### Others

Start `cspell-rs lsp`; it talks over standard input and output. It supports incremental changes, diagnostics, quick fixes, several workspace folders, and reloads the configuration when files change. As initialization options it takes `diagnosticLevel` and `numSuggestions`, with the values of the [settings for VS Code](editors/vscode/README.md).

## Compatibility

Output was compared line by line with the real cspell 10.7.0:

| Check | Lines | Different lines |
| --- | --- | --- |
| 14 open source repositories with `--dot .`, using their own config if any | 212,816 | 0 |
| 5 unusual configurations on 6 repositories | 205,686 | 0 |
| An npm `node_modules` folder | 35,501 | 0 |
| 25 language packages, 3 configurations each | 351,115 | 0 |
| `--show-suggestions` for words of 11 file types and 5 languages | 2,883 | 0 |
| JSON report of 6 repositories | 223,144 | 0 |
| JSON report of the same repositories, results from the cache | 210,924 | 0 |

The language server was compared too: for 2,922 files of 13 of these repositories it reports the same words at the same places.

`tests/cases.txt` holds 207 small cases (stdout, stderr and exit code) for overrides, globs, `.gitignore`, custom and compiled dictionaries, imports, configuration in JavaScript, directives in files, encodings, errors, standard input, reports, custom reporters, the cache and the other commands.

Known differences:

- For a config file that cannot be parsed, one extra line gives the reason.
- Some compiled dictionaries that cspell itself reads wrongly are read correctly: `.btrie` files with a string table (cspell misses some of their words), some `TrieXv1` and `TrieXv2` files, and `.trie` files with suggestions used as `flag-words` (cspell also forbids `1`, `2`, ...).
- The message for a damaged `.btrie` or `.gz` dictionary.
- Errors in the JSON report have the reason in `error.message`, and `progress` has no `perf` values.
- With `--cache`, files with an error are checked again, so that the error is shown every time. A new configuration file in a subfolder is noticed; cspell keeps the old results.
- `stdin` works with `--max-file-size`; cspell stops with an error.
- Bundled dictionaries are not files, so `trace` and `dictionaries` show `[bundled]` as their place.
- `trace` and `suggestions` go on after a dictionary that cannot be loaded, and show the error.
- `init` keeps the layout of a file that is there; cspell formats it again. `--no-comments` only leaves out new comments; cspell also removes yours.
- `link remove` prints what it removed and exits with 0; cspell exits with 1.
- With `--reporter default` and a custom reporter, their lines come in turns for each file, not for each word.
- cspell stops looking for suggestions after 0.5 s for each word, so on a slow machine it can show fewer.

## Other languages

Language packages work as in cspell, including compiled dictionaries (`.trie`, `.trie.gz`, `.btrie`). For Vietnamese:

```bash
npm install @cspell/dict-vi-vn
```

```json
{
  "import": ["@cspell/dict-vi-vn/cspell-ext.json"],
  "language": "en,vi"
}
```

## Speed

Apple Silicon, 10 cores, machine not idle; medians, `--no-progress .`:

| Input | cspell | cspell-rs | cspell-rs, 1 thread | Memory |
| --- | --- | --- | --- | --- |
| 1 file | 0.46 s | 0.02 s | 0.02 s | 367 → 15 MB |
| vue (680 files) | 2.02 s | 0.10 s | 0.30 s | 439 → 59 MB |
| vite (2,929 files) | 2.70 s | 0.16 s | 0.45 s | 623 → 71 MB |
| prettier (8,067 files) | 5.67 s | 0.37 s | 0.88 s | 566 → 61 MB |
| django (5,673 files) | 14.44 s | 0.62 s | 1.89 s | 755 → 205 MB |

With `--cache`, second run without changes:

| Input | cspell | cspell-rs | cspell-rs, `--cache-strategy metadata` |
| --- | --- | --- | --- |
| vue | 0.60 s | 0.04 s | 0.02 s |
| vite | 1.08 s | 0.12 s | 0.07 s |
| django | 4.98 s | 0.29 s | 0.19 s |

Language server, time until the editor has the answer:

| | |
| --- | --- |
| Start | 0.02 s |
| Open the first file (vue `renderer.ts`, 77 KB) | 0.09 s |
| Check after a change | about 0.02 s, after a pause of 0.08 s without typing |
| Quick fixes, first time | 0.2 s |
| Quick fixes, later | under 0.01 s |
| Memory with three files open | 47 MB |

A single "word" of 100 KB or more, joined with `_`, stays as slow as in cspell.

## Security

To report a vulnerability, see [SECURITY.md](SECURITY.md).

The program reads configuration, dictionaries and `.gitignore` files of projects that may not be trusted. It starts no other program and has no network access; only `--allow-js` lets it start Node.js for the configuration and reporters of the project. The language server never does.

These limits keep a project from blocking the program:

- A regular expression with look-ahead or back references stops after a number of steps; its remaining matches are not used.
- The interpreter for JavaScript configuration stops after 5 million steps.
- A glob with more than 10,000 characters or 50 nested brackets matches nothing.
- Packed files (`.gz`, and packages in `.zip` files of Yarn) may have 50 MB when unpacked, and compiled lists of flagged words 5 million nodes.
- Configuration and dictionaries have to be regular files, not devices or pipes.
- On Windows, the configuration of a project cannot name files of other computers (`\\host\share`), because Windows would send them the name of the user and a proof of the password. Such paths work once you give one yourself, as an argument or as the current folder.
- In a terminal, control codes in file names and texts are replaced. Output to files and pipes is not changed.

The configuration can name two files to write: the cache and the report. Both have to be inside the project (the Git repository, or the root folder), and a file with other content is never replaced. `init` does not follow a link of the project to a file outside of it. `--cache-location` on the command line can be anywhere. Do not restore a cache from people you do not trust: like the cache of cspell, it can say that a file has no problems.

In VS Code, `cspell-rs.path` from the settings of a project is only used in trusted workspaces.

`vendor/regress` is a copy of the crate with the step limit added. YAML is read with `saphyr-parser`, which has no unsafe code; aliases in a YAML file can add at most 64 MB.

## Not supported

- The settings `plugins` and `parser`, which are programs; a message says so.

Tested on macOS, Linux and Windows (x64 and ARM64). The output for the repositories above is the same as from cspell on macOS (Apple Silicon) and Linux (arm64). On Windows, both programs were compared on three of them (vue, flask, gin): 5,109 lines and their JSON reports, no line is different.

## Development

Reports and changes are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md).

```bash
cargo test
```

Test the extension in a real VS Code, with settings and extensions of its own:

```bash
cargo build --profile dev-fast && cd editors/vscode && npm test
```

Record the expected output again with the real cspell:

```bash
CSPELL=/path/to/node_modules/cspell/bin.mjs cargo test --test compat
```

`tests/expected-windows` holds the output that is different on Windows. The workflow `Record cspell on Windows` makes it again; it also compares both programs on real projects there.

Move to the newest cspell. This updates the bundled dictionaries, the default settings and the expected output, and reports what is different:

```bash
node tools/follow.mjs
```

The workflow `Follow cspell` does the same every week, without changing the repository, and opens an issue when something is different.

Update the licences after a change of the dependencies:

```bash
node tools/licences.mjs > THIRD-PARTY.txt
```

| File | Purpose |
| --- | --- |
| `src/config.rs`, `src/settings.rs` | finding, reading and merging configuration |
| `src/files.rs`, `src/glob.rs` | file search, globs, `.gitignore` |
| `src/check.rs` | settings of each file, regular expressions, limits |
| `src/validate.rs`, `src/split.rs` | which words of a line are wrong |
| `src/dict.rs`, `src/bundled.rs`, `build.rs` | dictionaries |
| `src/trie.rs` | compiled dictionaries |
| `src/suggest.rs` | search for close words |
| `src/session.rs` | configuration of each folder and check of one file, shared by the command line and the server |
| `src/cache.rs` | results of earlier runs |
| `src/report.rs` | JSON report, safe places for written files |
| `src/js_parse.rs`, `src/js.rs` | reading JavaScript configuration without running it |
| `src/node.rs` | Node.js for `--allow-js` |
| `src/transform.rs` | substitutions, soft word breaks |
| `src/paths.rs` | paths on Windows |
| `src/pnp.rs` | packages of Yarn Plug'n'Play |
| `src/lint.rs`, `src/commands.rs`, `src/setup.rs` | the commands |
| `src/lsp.rs`, `src/edit.rs` | language server, changes of configuration files |
| `src/jsre.rs`, `vendor/regress` | JavaScript regular expressions |
| `tests/hostile.rs` | projects made to block or crash the program |
| `tests/own.rs` | what cspell does not do: programs need permission, files keep their layout |
| `tests/cache.rs` | when cached results are used, places that are never written |
| `editors/vscode` | extension for VS Code |
| `editors/zed` | extension for Zed; starts the installed program |
| `npm` | npm packages with the programs |
| `action.yml`, `tools/action.sh` | action for GitHub |

## Licence

MIT, see [LICENSE](LICENSE). The checking rules are ported from cspell (MIT).

The bundled dictionaries come from [cspell-dicts](https://github.com/streetsidesoftware/cspell-dicts) and have their own licences, listed in [assets/DICTIONARIES.md](assets/DICTIONARIES.md). Most are MIT; the list of common misspellings is CC BY-SA 4.0. The licences of the Rust crates are in [THIRD-PARTY.txt](THIRD-PARTY.txt).
