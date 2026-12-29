import { type CollectionEntry, getCollection } from 'astro:content';

/** The parts of the list of pages, in their order. */
export const GROUPS = ['Start here', 'Reference'] as const;

export type Page = CollectionEntry<'docs'>;

/** Every page of the docs, in the order of the list. */
export async function pages(): Promise<Page[]> {
	const all = await getCollection('docs');
	return all.sort(
		(a, b) => GROUPS.indexOf(a.data.group) - GROUPS.indexOf(b.data.group) || a.data.order - b.data.order,
	);
}

export function address(page: Page): string {
	return `/docs/${page.id}/`;
}
