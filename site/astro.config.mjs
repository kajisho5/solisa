// @ts-check
import { defineConfig } from 'astro/config';

// GitHub Pages のプロジェクトサイト（https://kajisho5.github.io/solisa/）として公開する。
export default defineConfig({
  site: 'https://kajisho5.github.io',
  base: '/solisa',
  trailingSlash: 'always',
});
