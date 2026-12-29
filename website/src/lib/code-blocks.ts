/** How the code blocks of the docs look, and what is copied from them. All of it happens when the site is built. */
import type { ShikiTransformer, ThemeRegistration } from 'shiki';

const INK = '#111111';
const GREY = '#666666';
const RUST = '#b0452a';

/** Names are black, punctuation and comments are grey, and what a reader would change is rust. */
export const theme: ThemeRegistration = {
	name: 'wtctl',
	type: 'light',
	fg: INK,
	bg: '#f6f6f6',
	settings: [
		{ scope: ['comment', 'source.yaml punctuation'], settings: { foreground: GREY } },
		{ scope: ['source.yaml string', 'source.yaml constant'], settings: { foreground: RUST } },
		{ scope: 'source.yaml entity.name.tag', settings: { foreground: INK } },
		{ scope: 'source.json punctuation', settings: { foreground: GREY } },
		{ scope: 'source.json string.quoted.double', settings: { foreground: RUST } },
		{ scope: 'source.json support.type.property-name', settings: { foreground: INK } },
	],
};

const PROMPT = '$ ';

/**
 * Puts each block into a frame with its title and with the text to copy. A block of the language `console` holds commands,
 * each after a prompt, and their output. Only the commands are copied.
 */
export const frame: ShikiTransformer = {
	name: 'frame',
	line(line, number) {
		if (this.options.lang !== 'console') return;
		const text = this.source.split('\n')[number - 1];
		line.children = text.startsWith(PROMPT)
			? [span('prompt', PROMPT), { type: 'text', value: text.slice(PROMPT.length) }]
			: [span('output', text)];
	},
	pre(pre) {
		// The frame has the colours, and the style sheet of the docs the rest.
		delete pre.properties.style;
	},
	root(root) {
		const title = /title="([^"]*)"/.exec(this.options.meta?.__raw ?? '')?.[1];
		root.children = [
			{
				type: 'element',
				tagName: 'figure',
				properties: { class: 'code', 'data-text': textToCopy(this.source, this.options.lang) },
				children: [
					...(title
						? [
								{
									type: 'element' as const,
									tagName: 'figcaption',
									properties: {},
									children: [{ type: 'text' as const, value: title }],
								},
							]
						: []),
					...root.children.filter((child) => child.type === 'element'),
				],
			},
		];
	},
};

function textToCopy(source: string, lang: string): string {
	if (lang !== 'console') return source;
	return source
		.split('\n')
		.filter((line) => line.startsWith(PROMPT))
		.map((line) => line.slice(PROMPT.length))
		.join('\n');
}

function span(name: string, value: string) {
	return {
		type: 'element' as const,
		tagName: 'span',
		properties: { class: name },
		children: [{ type: 'text' as const, value }],
	};
}
