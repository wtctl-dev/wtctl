/**
 * Makes every button with `data-copy` copy that text, and say so for a moment. A code block of the docs gets its button
 * here, from the one in the template of the page.
 */

const SAYS_SO_FOR = 2000;

const template = document.querySelector<HTMLTemplateElement>('#copy-button');
for (const block of document.querySelectorAll<HTMLElement>('figure[data-text]')) {
	const button = template?.content.querySelector('button')?.cloneNode(true);
	if (!(button instanceof HTMLButtonElement)) break;
	button.dataset.copy = block.dataset.text;
	block.append(button);
}

const buttons = document.querySelectorAll<HTMLButtonElement>('button[data-copy]');

// One place for all buttons tells a screen reader what has happened. It does not read a button again whose name changes.
const announcement = document.createElement('p');
announcement.className = 'for-readers';
announcement.role = 'status';
if (buttons.length > 0) document.body.append(announcement);

for (const button of buttons) {
	const label = button.querySelector('.label');
	let timer: number | undefined;

	button.hidden = false;
	button.addEventListener('click', async () => {
		const copied = await copy(button.dataset.copy ?? '');
		const words = copied ? 'Copied' : 'Not copied';
		if (label) label.textContent = words;
		announcement.textContent = words;
		button.dataset.result = copied ? 'copied' : 'failed';
		clearTimeout(timer);
		timer = window.setTimeout(() => {
			if (label) label.textContent = 'Copy';
			announcement.textContent = '';
			delete button.dataset.result;
		}, SAYS_SO_FOR);
	});
}

/** Whether the text is on the clipboard now. A browser can refuse it, such as on a page without HTTPS. */
async function copy(text: string): Promise<boolean> {
	try {
		await navigator.clipboard.writeText(text);
		return true;
	} catch {
		return false;
	}
}

// Makes this file a module, so that its names are its own.
export {};
