/** Makes every button with `data-copy` copy that text, and say so for a moment. */

const SAYS_SO_FOR = 2000;

const buttons = document.querySelectorAll<HTMLButtonElement>('button[data-copy]');

// One place for all buttons tells a screen reader what has happened. It does not read a button again whose name changes.
const status = document.createElement('p');
status.className = 'for-readers';
status.role = 'status';
if (buttons.length > 0) document.body.append(status);

for (const button of buttons) {
	const label = button.querySelector('.label');
	let timer: number | undefined;

	button.hidden = false;
	button.addEventListener('click', async () => {
		const copied = await copy(button.dataset.copy ?? '');
		const words = copied ? 'Copied' : 'Not copied';
		if (label) label.textContent = words;
		status.textContent = words;
		button.dataset.result = copied ? 'copied' : 'failed';
		clearTimeout(timer);
		timer = window.setTimeout(() => {
			if (label) label.textContent = 'Copy';
			status.textContent = '';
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
