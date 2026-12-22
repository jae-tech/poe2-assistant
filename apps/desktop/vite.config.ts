import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [
    tailwindcss(),
    // A static single-page app: Tauri serves the files, no Node server runs.
    sveltekit({
      compilerOptions: { runes: ({ filename }) => !filename.split(/[/\\]/).includes('node_modules') || undefined },
      adapter: adapter({ fallback: 'index.html' })
    })
  ],
  clearScreen: false,
  server: { host: '127.0.0.1', port: 1420, strictPort: true },
  test: { include: ['src/**/*.test.ts'] }
});
