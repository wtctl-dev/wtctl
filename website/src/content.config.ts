import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { defineCollection, reference } from 'astro:content';
import { GROUPS } from './lib/docs';

const docs = defineCollection({
	loader: glob({ base: './src/content/docs', pattern: '*.{md,mdx}' }),
	schema: z.strictObject({
		title: z.string(),
		/** The name of the page in lists, when the title is too long for them. */
		label: z.string().optional(),
		/** The first sentence of the page. */
		description: z.string(),
		/** What a search engine shows, and a chat when somebody shares the page. There, it stands without the rest of the site. */
		search: z.strictObject({ title: z.string().max(52), description: z.string().max(155) }),
		/** A few words for the home page, which lists the pages that have them. */
		summary: z.string().optional(),
		group: z.enum(GROUPS),
		/** The place in the group. */
		order: z.number(),
		/** Whether the sections are steps, which are numbered. */
		steps: z.boolean().default(false),
		/** The page to read next, when it is not the next one in the list. */
		next: reference('docs').optional(),
	}),
});

export const collections = { docs };
