// Moves to another version of cspell and reports what is different.
// Usage: node tools/follow.mjs [version] [folder with projects]
// Without a version: the newest one. Changes assets/, tests/expected/ and tests/cspell/; writes target/follow/report.md if anything is different.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const work = path.join(root, 'target/follow');
const tests = path.join(root, 'tests/cspell');
const run = (cmd, args, cwd = root, env = {}) => execFileSync(cmd, args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 1 << 30, env: { ...process.env, ...env } }).trimEnd();
const json = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));
const packages = () => Object.fromEntries(Object.entries(json(path.join(tests, 'package-lock.json')).packages).filter(([name]) => name).map(([name, p]) => [name.replace(/^.*node_modules\//, ''), p.version]));
const log = (text) => console.log(`-- ${text}`);

const before = json(path.join(tests, 'package.json')).dependencies.cspell;
const version = process.argv[2] || run('npm', ['view', 'cspell', 'version']);
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`not a version: ${version}`);
fs.rmSync(work, { recursive: true, force: true });
fs.mkdirSync(work, { recursive: true });

// The programs with the old and the new dictionaries.
const build = (name) => {
    log(`build: ${name}`);
    run('cargo', ['build', '--locked', '--quiet', '--profile', 'dev-fast']);
    const program = path.join(work, name);
    fs.copyFileSync(path.join(root, 'target/dev-fast/cspell-rs'), program);
    return program;
};
const oldProgram = build('old');

log(`cspell ${before} -> ${version}`);
const oldPackages = packages();
// Without the lock file, as for somebody who installs cspell today.
for (const name of ['package-lock.json', 'node_modules']) fs.rmSync(path.join(tests, name), { recursive: true, force: true });
run('npm', ['install', '--ignore-scripts', '--no-audit', '--no-fund', '--save-exact', `cspell@${version}`], tests);
const newPackages = packages();
const modules = path.join(tests, 'node_modules');
const cspell = path.join(modules, 'cspell/bin.mjs');
run('node', ['tools/extract.mjs', modules, 'assets']);
const newProgram = build('new');

log('recorded cases');
run('cargo', ['test', '--locked', '--quiet', '--test', 'compat'], root, { CSPELL: cspell });
const recorded = run('git', ['status', '--porcelain', '--', 'tests/expected']).split('\n').filter(Boolean).map((l) => path.basename(l.slice(3), '.txt'));
const again = spawnSync('cargo', ['test', '--locked', '--quiet', '--test', 'compat'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 30 });
const wrong = [...again.stdout.matchAll(/^== (.*)$/gm)].map((m) => m[1]);
if (again.status !== 0 && !wrong.length) throw new Error(again.stdout + again.stderr);

// Differences of two outputs, as `diff` counts them.
const compare = (a, b) => {
    const out = spawnSync('diff', [a, b], { encoding: 'utf8', maxBuffer: 1 << 30 });
    if (out.status > 1) throw new Error(out.stderr);
    return out.stdout.split('\n').filter((l) => /^[<>]/.test(l));
};
const projects = process.argv[3] ? fs.readdirSync(process.argv[3]).filter((p) => fs.statSync(path.join(process.argv[3], p)).isDirectory()).sort() : [];
const rows = [];
for (const project of projects) {
    const file = (name) => path.join(work, `${project}.${name}.txt`);
    for (const [name, cmd] of [['cspell', ['node', cspell]], ['old', [oldProgram]], ['new', [newProgram]]]) {
        const out = spawnSync(cmd[0], [...cmd.slice(1), '--no-color', '--no-progress', '--dot', '.'], { cwd: path.join(process.argv[3], project), encoding: 'utf8', maxBuffer: 1 << 30 });
        if (out.status === null || out.status > 1) throw new Error(`${name} in ${project}: ${out.status} ${out.signal} ${out.stderr.slice(0, 500)}`);
        if (!/Files checked: [1-9]/.test(out.stderr)) throw new Error(`${name} checked no files in ${project}: ${out.stderr.slice(0, 500)}`);
        fs.writeFileSync(file(name), out.stdout);
    }
    const lines = fs.readFileSync(file('cspell'), 'utf8').split('\n').length - 1;
    rows.push({ project, lines, old: compare(file('cspell'), file('old')), new: compare(file('cspell'), file('new')) });
    log(`${project}: ${lines} lines, different ${rows.at(-1).old.length}, with the new dictionaries ${rows.at(-1).new.length}`);
}

const changed = Object.keys({ ...oldPackages, ...newPackages }).filter((p) => oldPackages[p] !== newPackages[p] && /dict-|^cspell$|filetypes|bundled/.test(p));
const code = wrong.length > 0 || rows.some((r) => r.new.length);
if (version === before && !code && !recorded.length && !rows.some((r) => r.old.length)) {
    log('nothing is different');
    process.exit();
}
const list = (title, items, show = (x) => `- \`${x.replaceAll('`', '')}\``) => (items.length ? `\n### ${title}\n\n${items.slice(0, 40).map(show).join('\n')}\n${items.length > 40 ? `- and ${items.length - 40} more\n` : ''}` : '');
const samples = rows.filter((r) => r.new.length).map((r) => `${r.project}\n${r.new.slice(0, 10).map((l) => l.slice(0, 200)).join('\n')}`).join('\n\n').replaceAll('```', '');
const report = `${version === before ? `The dictionaries of cspell ${version} have changed.` : `[cspell ${version}](https://github.com/streetsidesoftware/cspell/releases/tag/v${version}) is out; this program follows ${before}.`} ${code ? '**The code has to change too**, see below.' : 'New dictionaries and settings are enough, the code can stay as it is.'}

To update, run this and commit the result:

\`\`\`bash
node tools/follow.mjs ${version}
\`\`\`
${rows.length ? `\n| Project | Lines | Different now | Different after the update |\n| --- | --- | --- | --- |\n${rows.map((r) => `| ${r.project} | ${r.lines} | ${r.old.length} | ${r.new.length} |`).join('\n')}\n` : ''}${samples && `\n### Different after the update\n\n\`<\` is cspell, \`>\` is this program.\n\n\`\`\`\n${samples}\n\`\`\`\n`}${list('Cases that fail after the update', wrong)}${list('Cases with another output of cspell', recorded)}${list('Packages', changed, (p) => `- ${p}: ${oldPackages[p] || 'new'} → ${newPackages[p] || 'removed'}`)}`;
fs.writeFileSync(path.join(work, 'report.md'), report);
log(`see ${path.relative(process.cwd(), path.join(work, 'report.md'))}`);
