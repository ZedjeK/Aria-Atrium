/// <reference types="vitest/config" />
// Interface d'Aria Atrium : Vite compile le Svelte dans dist\, que Tauri embarque dans l'exe.
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig, type Plugin } from 'vite';
import { degeler } from './src/lib/prototypes-geles.ts';

// Sans cela, la fenêtre de l'appli reste vide (voir src/lib/prototypes-geles.ts).
const xtermAvecPrototypesGeles: Plugin = {
  name: 'xterm-prototypes-geles',
  enforce: 'pre',
  transform(code, id) {
    return /@xterm[\\/]xterm[\\/]lib[\\/]xterm\.mjs$/.test(id) ? { code: degeler(code), map: null } : null;
  },
};

export default defineConfig({
  plugins: [xtermAvecPrototypesGeles, svelte()],
  // Le paquet du socle est en Svelte et TypeScript : le pré-empaquetage de Vite plante dessus.
  // xterm n'est pas pré-empaqueté non plus, pour que la réécriture vaille aussi en développement.
  optimizeDeps: { exclude: ['aria-interface', '@xterm/xterm'] },
  // Le port de développement que Tauri attend (devUrl de appli\tauri.conf.json).
  server: { port: 1420, strictPort: true, host: '127.0.0.1' },
  clearScreen: false,
  build: {
    // WebView2 suit Chromium : pas besoin de code pour les vieux navigateurs.
    target: 'chrome120',
    // Pas de police ni d'image glissée dans le code en data: : la politique de sécurité ne l'accepte pas.
    assetsInlineLimit: 0,
    sourcemap: false,
  },
  test: {
    include: ['src/**/*.test.ts'],
    environment: 'node',
  },
});
