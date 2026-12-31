//! Command line spell checker that reads cspell configuration files and prints cspell output.
mod bundled;
mod cache;
mod check;
mod commands;
mod cli;
mod config;
mod dict;
mod edit;
mod files;
mod filetypes;
mod glob;
mod indoc;
mod js;
mod js_parse;
mod jsre;
mod lint;
mod lsp;
mod node;
mod paths;
mod pnp;
mod report;
mod session;
mod setup;
mod settings;
mod split;
mod suggest;
mod template;
mod term;
mod transform;
mod trie;
mod uni;
mod validate;
mod weights;
mod yaml;

use anyhow::Result;
use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const STACK: usize = 32 << 20;

fn start(mut args: Vec<OsString>) -> Result<ExitCode> {
    paths::allow_network(&paths::cwd().unwrap_or_default());
    args.iter().filter_map(|a| a.to_str()).for_each(|a| paths::allow_network(a.split_once('=').map_or(a, |p| p.1)));
    let name = args.get(1).and_then(|a| a.to_str()).unwrap_or("").to_owned();
    match &*name {
        // Editors often add arguments such as `--stdio`.
        "lsp" => return Ok(lsp::serve()),
        "lint" => drop(args.remove(1)),
        "trace" => return commands::trace(cli::command(args)),
        "suggestions" | "sug" | "suggest" => return commands::suggestions(cli::command(args)),
        "dictionaries" => return commands::dictionaries(cli::command(args)),
        "check" => return commands::check(cli::command(args)),
        "init" => return setup::init(cli::command(args)),
        "link" => return setup::link(cli::command(args)),
        _ => {}
    }
    lint::run(cli::parse(args))
}

fn main() -> ExitCode {
    #[cfg(windows)]
    term::enable_codes();
    // Glob patterns are matched recursively.
    let _ = rayon::ThreadPoolBuilder::new().stack_size(STACK).build_global();
    let thread = std::thread::Builder::new().stack_size(STACK).spawn(|| start(std::env::args_os().collect()));
    match thread.unwrap().join().unwrap_or_else(|_| Ok(ExitCode::from(101))) {
        Ok(code) => code,
        Err(e) => {
            let mut err = term::stderr();
            let _ = writeln!(err, "{e:#}").and_then(|()| err.flush());
            ExitCode::FAILURE
        }
    }
}
