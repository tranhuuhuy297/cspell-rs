# Changelog

## 0.1.2

- Action for GitHub
- The program and the extension for VS Code are the same as in 0.1.1

## 0.1.1

- Security: a small `cspell.yaml` that repeats a long text with aliases could fill the memory; there is a limit now. YAML is read without unsafe code
- VS Code extension: icon, description
- YAML is read like in cspell in more cases, for example numbers with a leading zero and files with several documents
- Very long identifiers are split much faster (#5, by Pybsama)
- The tests also run on macOS with an Intel processor

## 0.1.0

First release: the commands of cspell 10.7.0 with the same output, language server, extension for VS Code. For macOS, Linux and Windows, x64 and ARM64.
