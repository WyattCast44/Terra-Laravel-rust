import laravel from 'laravel-vite-plugin';
import { defineConfig } from 'vite';

// Builds into public/build with a manifest that Laravel Rust's `vite(..)`
// template helper reads. Every asset is bundled locally, so the map page
// needs no CDN; the packaged desktop app depends on that.
export default defineConfig({
    plugins: [
        laravel({
            input: ['resources/css/app.css', 'resources/js/map.ts'],
            refresh: ['resources/views/**'],
        }),
    ],
    build: {
        // Clear old bundles, so the desktop app doesn't package them.
        emptyOutDir: true,
        // MapLibre is one ~1 MB chunk; it loads once from disk or cache.
        chunkSizeWarningLimit: 1200,
    },
});
