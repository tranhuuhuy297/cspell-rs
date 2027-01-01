# cspell-rs for VS Code

Checks spelling while you type, with the same rules, configuration files and dictionaries as [cspell](https://github.com/streetsidesoftware/cspell) on the command line. The checker is a program written in Rust that comes with the extension.

![A wrong word with its quick fixes](https://github.com/tranhuuhuy297/cspell-rs/raw/HEAD/images/quick-fix.png)

- Unknown words are underlined; the quick fix (`Cmd+.` or `Ctrl+.`) offers close words.
- The quick fix also adds a word to the nearest configuration file, or to a dictionary with `addWords`. Without a configuration it creates `cspell.json` in the workspace folder.
- Changes of configuration files and dictionaries apply right away.
- `files`, `ignorePaths`, `overrides` and `useGitignore` decide which files are checked, as for `cspell` without arguments.

Turn off the extension "Code Spell Checker", otherwise every word is reported twice.

| Setting | Default | |
| --- | --- | --- |
| `cspell-rs.enable` | `true` | Check spelling |
| `cspell-rs.path` | | Program to use instead of the one in the extension |
| `cspell-rs.diagnosticLevel` | `Information` | `Error`, `Warning`, `Information` or `Hint` |
| `cspell-rs.numSuggestions` | `8` | Suggestions for each word |
| `cspell-rs.trace.server` | `off` | Log messages to the output panel |

`cSpell.*` settings of "Code Spell Checker" are not read. `cspell.config.js` and other JavaScript configuration files are read without running them; one that has to be run is refused with a message.

The same checker works on the command line and in CI: see [cspell-rs](https://github.com/tranhuuhuy297/cspell-rs). This is an independent project, not made or endorsed by the authors of cspell. Please [report](https://github.com/tranhuuhuy297/cspell-rs/issues/new/choose) words that cspell finds and this extension does not, or the reverse.
