import { defineConfig } from 'vite'

export default defineConfig(({ mode }) => ({
  // Relative links, so the page works in any folder of a web server.
  base: './',
  worker: { format: 'es' },
  build: mode === 'bench' ? { outDir: '../dist/bench', emptyOutDir: true, rolldownOptions: { input: 'bench/index.html' } } : { target: 'es2024' },
}))
