import maplibregl, { type StyleSpecification } from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import { Protocol } from 'pmtiles';
import protomapsLayers from 'protomaps-themes-base';
import '../css/app.css';

/**
 * The protected map page: an online raster source and the user's imported
 * PMTiles archive. Archive tiles are read with HTTP range requests from the
 * app's own origin, and the vector style's glyphs and sprites are served
 * from /map-assets, so the archive renders with no external requests.
 */

const container = document.getElementById('map') as HTMLDivElement;
const select = document.getElementById('source-select') as HTMLSelectElement;
const banner = document.getElementById('map-error') as HTMLParagraphElement;
const data = container.dataset;
const origin = window.location.origin;

const online = {
    tiles: data.onlineTiles ?? '',
    attribution: data.onlineAttribution ?? '',
    maxZoom: Number(data.onlineMaxZoom ?? 19),
};

const archive = data.archiveUrl
    ? {
          url: `pmtiles://${origin}${data.archiveUrl}`,
          vector: data.archiveType === 'mvt',
          minZoom: Number(data.archiveMinZoom),
          maxZoom: Number(data.archiveMaxZoom),
          bounds: [
              Number(data.archiveWest),
              Number(data.archiveSouth),
              Number(data.archiveEast),
              Number(data.archiveNorth),
          ] as [number, number, number, number],
      }
    : null;

type SourceId = 'online' | 'archive';

const protocol = new Protocol();
maplibregl.addProtocol('pmtiles', protocol.tile);

function onlineStyle(): StyleSpecification {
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

function archiveStyle(): StyleSpecification {
    if (!archive) throw new Error('No archive is selected.');

    if (!archive.vector) {
        return {
            version: 8,
            sources: { archive: { type: 'raster', url: archive.url, tileSize: 256 } },
            layers: [{ id: 'archive', type: 'raster', source: 'archive' }],
        };
    }

    // The Protomaps light style for basemap schema v3 (protomaps-themes-base
    // 3.x), which matches the fixture archive. Glyphs and sprites come from
    // this origin.
    return {
        version: 8,
        glyphs: `${origin}/map-assets/fonts/{fontstack}/{range}.pbf`,
        sprite: `${origin}/map-assets/sprites/light`,
        sources: {
            archive: {
                type: 'vector',
                url: archive.url,
                attribution: '© OpenStreetMap contributors',
            },
        },
        layers: protomapsLayers('archive', 'light'),
    };
}

function styleFor(source: SourceId): StyleSpecification {
    return source === 'archive' && archive ? archiveStyle() : onlineStyle();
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

const initial = (select.value as SourceId) ?? 'online';

const map = new maplibregl.Map({
    container,
    style: styleFor(initial),
    ...(initial === 'archive' && archive
        ? { bounds: archive.bounds, fitBoundsOptions: { padding: 24 } }
        : { center: [0, 20] as [number, number], zoom: 1.5 }),
    attributionControl: { compact: true },
});

map.addControl(new maplibregl.NavigationControl(), 'top-right');
map.addControl(new maplibregl.ScaleControl(), 'bottom-left');

// Expose the map for the end-to-end checks.
(window as unknown as { terraMap: maplibregl.Map }).terraMap = map;

// Report failures briefly, once per burst. The other source stays selectable.
let reported = false;
map.on('error', (event) => {
    const sourceId = (event as { sourceId?: string }).sourceId;
    if (reported || (sourceId !== 'online' && sourceId !== 'archive')) return;
    reported = true;
    window.setTimeout(() => (reported = false), 10000);

    if (sourceId === 'online') {
        showError(
            navigator.onLine
                ? 'The online basemap is unavailable right now.'
                : 'You are offline, so the online basemap can’t load.',
        );
    } else {
        showError('The PMTiles archive couldn’t be read.');
    }
});

window.addEventListener('online', clearError);
window.addEventListener('offline', () => {
    if (select.value === 'online') showError('You are offline, so the online basemap can’t load.');
});

function csrfToken(): string {
    return document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
}

select.addEventListener('change', () => {
    const source = select.value as SourceId;
    clearError();
    map.setStyle(styleFor(source), { diff: false });
    if (source === 'archive' && archive) {
        map.fitBounds(archive.bounds, { padding: 24, duration: 0 });
    }

    // Remember the choice. A failure here only means it won't be restored.
    fetch('/map/source', {
        method: 'POST',
        headers: {
            'Content-Type': 'application/json',
            Accept: 'application/json',
            'X-CSRF-TOKEN': csrfToken(),
        },
        body: JSON.stringify({ source }),
    }).catch(() => undefined);
});
