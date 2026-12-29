// @ts-check
import { defineConfig, fontProviders } from 'astro/config';

import mdx from '@astrojs/mdx';
import vue from '@astrojs/vue';
import { frame, theme } from './src/lib/code-blocks.ts';

// https://astro.build/config
export default defineConfig({
  site: 'https://wtctl.dev',
  integrations: [mdx(), vue()],
  redirects: { '/docs': '/docs/get-started/' },
  markdown: { shikiConfig: { theme, transformers: [frame] } },
  // The build downloads the fonts, and the site serves them itself. No visitor contacts Google.
  fonts: [
    {
      provider: fontProviders.google(),
      name: 'Host Grotesk',
      cssVariable: '--font-host-grotesk',
      weights: ['300 800'],
      styles: ['normal'],
      subsets: ['latin'],
      fallbacks: ['sans-serif'],
    },
    {
      provider: fontProviders.google(),
      name: 'Geist Mono',
      cssVariable: '--font-geist-mono',
      weights: ['100 900'],
      styles: ['normal'],
      subsets: ['latin'],
      fallbacks: ['monospace'],
    },
  ],
});
