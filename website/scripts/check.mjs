// Finds links of the site that lead nowhere, and examples of the project config that wtctl does not accept.
// It reads the links from the built site in `dist`, and runs the wtctl that `WTCTL` names, or the one in `target/debug`.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

const website = resolve(import.meta.dirname, '..');
const dist = join(website, 'dist');
const docs = join(website, 'src/content/docs');
const wtctl = resolve(process.env.WTCTL ?? join(website, '../target/debug/wtctl'));

const SITE = 'https://wtctl.dev';

if (!existsSync(wtctl)) {
	console.error(`There is no wtctl at ${wtctl}. Run \`cargo build\`, or name one with \`WTCTL\`.`);
	process.exit(1);
}

const links = wrongLinks();
const examples = wrongExamples();
const problems = [...links.problems, ...examples.problems];

for (const problem of problems) console.error(problem);
for (const file of examples.skipped) console.log(`Not checked, because it is no project config: ${file}`);
console.log(`Checked ${links.count} links and ${examples.count} examples. Problems: ${problems.length}.`);
process.exit(problems.length > 0 ? 1 : 0);

function wrongLinks() {
	const problems = [];
	let count = 0;
	for (const file of readdirSync(dist, { recursive: true }).filter((name) => name.endsWith('.html'))) {
		const page = `/${file.replace(/index\.html$/, '')}`;
		for (const [, link] of readFileSync(join(dist, file), 'utf8').matchAll(/\s(?:href|src)="([^"]*)"/g)) {
			const url = new URL(link.replaceAll('&amp;', '&'), SITE + page);
			if (url.origin !== SITE) continue;
			count += 1;
			const target = builtFile(decodeURIComponent(url.pathname));
			if (!target) {
				problems.push(`${page}: the link \`${link}\` leads to a page that does not exist`);
			} else if (url.hash && !hasId(target, decodeURIComponent(url.hash.slice(1)))) {
				problems.push(`${page}: the link \`${link}\` leads to a heading that does not exist`);
			}
		}
	}
	return { count, problems };
}

function builtFile(path) {
	return [join(dist, path), join(dist, path, 'index.html')].find((file) => existsSync(file) && statSync(file).isFile());
}

function hasId(file, id) {
	return readFileSync(file, 'utf8').includes(` id="${id}"`);
}

/**
 * Validates every example of a project config. One in the folder of an app, such as `apps/web/wtctl.yaml`, is validated with
 * the example of the same page that includes it. YAML with the title of another file is skipped, and named.
 */
function wrongExamples() {
	const problems = [];
	const skipped = [];
	let count = 0;
	for (const name of readdirSync(docs)) {
		const included = new Map();
		const configs = [];
		for (const block of codeBlocks(readFileSync(join(docs, name), 'utf8')).filter(({ lang }) => /^ya?ml$/i.test(lang))) {
			const { title, line } = block;
			if (title === undefined || /^wtctl\.ya?ml$/.test(title)) configs.push(block);
			else if (!/\/wtctl\.ya?ml$/.test(title)) skipped.push(`${name}, line ${line}, ${title}`);
			else if (included.has(dirname(title))) problems.push(`${name}: line ${line} is the second example of \`${title}\``);
			else included.set(dirname(title), block);
		}

		for (const { line, text } of configs) {
			count += 1;
			const folders = foldersIn(text);
			const parts = folders.filter((folder) => included.has(folder)).map((folder) => included.get(folder));
			for (const part of parts) part.isUsed = true;
			const problem = validate(text, folders, parts);
			if (problem) problems.push(`${name}: the example at line ${line} is not valid\n${problem}`);
		}
		for (const { line, title } of [...included.values()].filter(({ isUsed }) => !isUsed)) {
			problems.push(`${name}: no example includes \`${title}\` at line ${line}`);
		}
	}
	return { count, problems, skipped };
}

/** Every code block, however it is fenced, without the indentation that it has in a list. */
function codeBlocks(markdown) {
	const blocks = [];
	let open;
	for (const [index, line] of markdown.split(/\r?\n/).entries()) {
		const fence = /^([\s>]*)(`{3,}|~{3,})\s*(\S*)(.*)$/.exec(line);
		if (open) {
			const isEnd = fence && fence[2].startsWith(open.fence) && !fence[3];
			if (isEnd) open = undefined;
			else open.block.text += `${line.slice(open.indent)}\n`;
		} else if (fence) {
			const [, before, marks, lang, rest] = fence;
			const block = { line: index + 1, lang, title: /title=["']([^"']*)["']/.exec(rest)?.[1], text: '' };
			blocks.push(block);
			open = { fence: marks, indent: before.length, block };
		}
	}
	return blocks;
}

/** The folders of apps that a config names. wtctl wants them to exist. */
function foldersIn(config) {
	const paths = [...config.matchAll(/\bpath: *["']?([\w./-]+)/g)].map(([, path]) => path);
	const include = /^include:((?: *\[[^\]]*\])|(?:\n *- .*)+)/m.exec(config)?.[1] ?? '';
	return [...paths, ...include.matchAll(/[\w./][\w./-]*/g)].map(String);
}

/** Adds what `wtctl init` writes to a part of a config. It goes to the end, so that the numbers of the lines stay right. */
function complete(config) {
	const has = (key) => new RegExp(`^${key}:`, 'm').test(config);
	const lines = [config];
	if (!has('project')) {
		lines.push('project: a1b2c3d4');
		if (!has('namespace') && !has('namespaces')) lines.push('namespace: root');
	}
	return lines.join('\n');
}

/** What wtctl says about a config that it does not accept. */
function validate(config, folders, parts) {
	const home = mkdtempSync(join(tmpdir(), 'wtctl-example-'));
	try {
		const repo = join(home, 'repo');
		for (const folder of ['.', ...folders]) mkdirSync(join(repo, folder), { recursive: true });
		writeFileSync(join(repo, 'wtctl.yaml'), complete(config));
		for (const { title, text } of parts) writeFileSync(join(repo, title), text);
		// Nothing that belongs to the user can have an effect.
		const options = { cwd: repo, encoding: 'utf8', env: { PATH: process.env.PATH, HOME: home } };
		run('git', ['init', '--quiet'], options);
		const { status, stdout, stderr } = run(wtctl, ['validate'], options);
		return status === 0 ? undefined : (stderr || stdout).trim().replaceAll(`${repo}/`, '');
	} finally {
		rmSync(home, { recursive: true });
	}
}

function run(program, args, options) {
	const result = spawnSync(program, args, options);
	if (result.error) throw result.error;
	return result;
}
