import maplibregl, { type StyleSpecification } from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import '../css/app.css';

/**
 * The protected map page. Step 1 of the proof of concept: one online raster
 * source. The source selector is already wired so the PMTiles source can be
 * added in step 3 without changing the page's shape.
 */

const container = document.getElementById('map') as HTMLDivElement;
const select = document.getElementById('source-select') as HTMLSelectElement;
const banner = document.getElementById('map-error') as HTMLParagraphElement;

const online = {
    tiles: container.dataset.onlineTiles ?? '',
    attribution: container.dataset.onlineAttribution ?? '',
    maxZoom: Number(container.dataset.onlineMaxZoom ?? 19),
};

type SourceId = 'online';

function styleFor(source: SourceId): StyleSpecification {
    switch (source) {
        case 'online':
            return {
                version: 8,
                sources: {
                    online: {
                        type: 'raster',
                        tiles: [online.tiles],
                        tileSize: 256,
                        maxzoom: online.maxZoom,
                        attribution: online.attribution,
                    },
                },
                layers: [{ id: 'online', type: 'raster', source: 'online' }],
            };
    }
}

let bannerTimer: number | undefined;

function showError(message: string): void {
    banner.textContent = message;
    banner.hidden = false;
    window.clearTimeout(bannerTimer);
    bannerTimer = window.setTimeout(() => (banner.hidden = true), 8000);
}

function clearError(): void {
    window.clearTimeout(bannerTimer);
    banner.hidden = true;
}

const map = new maplibregl.Map({
    container,
    style: styleFor(select.value as SourceId),
    center: [0, 20],
    zoom: 1.5,
    attributionControl: { compact: true },
});

map.addControl(new maplibregl.NavigationControl(), 'top-right');
map.addControl(new maplibregl.ScaleControl(), 'bottom-left');

// Tile failures from the online source mean the network or the provider is
// unavailable. Say so briefly, once per burst, and keep the map usable.
let reportedOffline = false;
map.on('error', (event) => {
    const sourceId = (event as { sourceId?: string }).sourceId;
    if (sourceId === 'online' && !reportedOffline) {
        reportedOffline = true;
        showError(
            navigator.onLine
                ? 'The online basemap is unavailable right now.'
                : 'You are offline, so the online basemap can’t load.',
        );
        window.setTimeout(() => (reportedOffline = false), 10000);
    }
});

window.addEventListener('online', clearError);
window.addEventListener('offline', () => showError('You are offline, so the online basemap can’t load.'));

select.addEventListener('change', () => {
    clearError();
    map.setStyle(styleFor(select.value as SourceId));
});
