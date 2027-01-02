import type { APIRoute } from 'astro';
import { address, pages } from '../lib/docs';

/** The list of all pages, which `robots.txt` names to search engines. */
export const GET: APIRoute = async ({ site }) => {
	const all = ['/', ...(await pages()).map(address)];
	const urls = all.map((path) => `\t<url><loc>${new URL(path, site)}</loc></url>\n`).join('');
	return new Response(
		`<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls}</urlset>\n`,
	);
};
