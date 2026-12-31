# Security

Please report a vulnerability in private: [Report a vulnerability](https://github.com/tranhuuhuy297/cspell-rs/security/advisories/new). Do not open an issue for it.

Say which version and system you use, and add the smallest project or file that shows the problem.

Fixes go into the next release; older versions get no fixes. One person maintains the project, so an answer can take some days.

## What counts

cspell-rs is meant to be safe on projects that you do not trust, without `--allow-js`. For example, these are vulnerabilities:

- A project runs a program, or makes cspell-rs write outside of the project
- A project makes cspell-rs or Windows contact another computer
- A small project makes it use very much memory or time, or crash
- File names or texts send control codes to the terminal

The [README](README.md#security) describes the limits. Results that are different from cspell are not vulnerabilities; please open an issue.
