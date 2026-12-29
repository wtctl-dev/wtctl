import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { defineCollection } from 'astro:content';
import { GROUPS } from './lib/docs';

const docs = defineCollection({
	loader: glob({ base: './src/content/docs', pattern: '*.{md,mdx}' }),
	schema: z.strictObject({
		title: z.string(),
		/** The first sentence of the page, which a search engine shows too. */
		description: z.string(),
		/** A few words for the list on the home page. */
		summary: z.string(),
		group: z.enum(GROUPS),
		/** The place in the group. */
		order: z.number(),
		/** Whether the sections are steps, which are numbered. */
		steps: z.boolean().default(false),
	}),
});

export const collections = { docs };
