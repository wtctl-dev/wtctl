/** Closes the menus of the page where they would be in the way. They are popovers, which open without a script. */
for (const menu of document.querySelectorAll<HTMLElement>('nav[popover]')) {
	const close = () => {
		if (menu.matches(':popover-open')) menu.hidePopover();
	};

	menu.addEventListener('click', (event) => {
		if (event.target instanceof Element && event.target.closest('a')) close();
	});
	// Where there is room, the list is a part of the page, and cannot be open too.
	matchMedia('(min-width: 960px)').addEventListener('change', close);
}
