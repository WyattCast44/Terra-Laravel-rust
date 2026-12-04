import maplibregl, { type StyleSpecification } from 'maplibre-gl';
import 'maplibre-gl/dist/maplibre-gl.css';
import { FileSource, PMTiles, Protocol, TileType } from 'pmtiles';
import protomapsLayers from 'protomaps-themes-base';
import '../css/app.css';

/**
 * The protected map page has three sources:
 *
 * - online: one raster tile server.
 * - local: a PMTiles file opened from this device. It is read in place with
 *   `File.slice`, so any size works and nothing is uploaded. It lasts until
 *   the page is left.
 * - archive: an archive the user chose to save to Terra. Its tiles are read
 *   with HTTP range requests from the app's own origin, and it reopens on the
 *   next visit.
 * - tiles:<id>: an archive in a tile folder on this computer (desktop only),
 *   which the server reads in place, also with range requests.
 *
 * Vector styles take their glyphs and sprites from /map-assets, so PMTiles
 * maps render with no external requests.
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

type Archive = {
    url: string;
    vector: boolean;
    bounds: [number, number, number, number];
};

// The saved archive and every archive in a tile folder, keyed by the
// selector's value ('archive' or 'tiles:<id>'). The server lists them.
const archives = new Map<string, Archive>(
    (
        JSON.parse(document.getElementById('pmtiles-sources')?.textContent ?? '[]') as Array<
            Archive & { source: string }
        >
    ).map(({ source, url, vector, bounds }) => [
        source,
        { url: `pmtiles://${origin}${url}`, vector, bounds },
    ]),
);

let local: Archive | null = null;

/** 'online', 'local', 'archive', or 'tiles:<id>'. */
type SourceId = string;

function archiveFor(source: SourceId): Archive | null {
    if (source === 'local') return local;
    return archives.get(source) ?? null;
}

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

function archiveStyle(archive: Archive): StyleSpecification {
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
    const archive = archiveFor(source);
    return archive ? archiveStyle(archive) : onlineStyle();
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
const initialArchive = archiveFor(initial);

const map = new maplibregl.Map({
    container,
    style: styleFor(initial),
    ...(initialArchive
        ? { bounds: initialArchive.bounds, fitBoundsOptions: { padding: 24 } }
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

function show(source: SourceId): void {
    clearError();
    map.setStyle(styleFor(source), { diff: false });
    const archive = archiveFor(source);
    if (archive) {
        map.fitBounds(archive.bounds, { padding: 24, duration: 0 });
    }
}

select.addEventListener('change', () => {
    const source = select.value as SourceId;
    show(source);

    // A file opened from this device isn't on the server, so there's nothing
    // to remember.
    if (source === 'local') return;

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

// Opening a PMTiles file: read its header in place and show it. Nothing leaves
// this device unless the user then chooses Save to Terra.
const form = document.getElementById('archive-form') as HTMLFormElement;
const input = document.getElementById('archive-input') as HTMLInputElement;
const save = document.getElementById('archive-save') as HTMLButtonElement;
const notice = document.getElementById('local-notice') as HTMLParagraphElement;
// Created when a file is first opened, so the menu has no empty row before.
let localOption: HTMLOptionElement | null = null;
const maxUploadBytes = Number(save.dataset.maxBytes);

function formatBytes(bytes: number): string {
    return bytes >= 1024 ** 3
        ? `${(bytes / 1024 ** 3).toFixed(1)} GB`
        : `${Math.max(1, Math.round(bytes / 1024 ** 2))} MB`;
}

async function readHeader(file: File) {
    const archive = new PMTiles(new FileSource(file));
    const header = await archive.getHeader();
    if (header.tileType === TileType.Unknown) {
        throw new Error('Unknown tile type.');
    }
    return { archive, header };
}

input.addEventListener('change', async () => {
    const file = input.files?.[0];
    if (!file) return;

    let opened;
    try {
        opened = await readHeader(file);
    } catch {
        input.value = '';
        showError(`${file.name} isn’t a PMTiles archive Terra can read. The map hasn’t changed.`);
        return;
    }

    const { archive, header } = opened;
    protocol.add(archive);
    local = {
        url: `pmtiles://${archive.source.getKey()}`,
        vector: header.tileType === TileType.Mvt,
        bounds: [header.minLon, header.minLat, header.maxLon, header.maxLat],
    };

    if (!localOption) {
        localOption = new Option('', 'local');
        select.options.add(localOption, 1);
    }
    localOption.textContent = `This device: ${file.name}`;
    select.value = 'local';
    show('local');

    const tooLarge = file.size > maxUploadBytes;
    save.hidden = false;
    save.disabled = tooLarge;
    save.textContent = 'Save to Terra';
    notice.textContent = tooLarge
        ? `Viewing ${file.name} (${formatBytes(file.size)}) from this device. It isn’t uploaded, and at over ${formatBytes(maxUploadBytes)} it’s too large to save to Terra, so open it again next time.`
        : `Viewing ${file.name} (${formatBytes(file.size)}) from this device. It isn’t uploaded. To reopen it next time, choose Save to Terra.`;
    notice.hidden = false;
});

form.addEventListener('submit', (event) => {
    if (!input.files?.length) {
        event.preventDefault();
        return;
    }
    save.disabled = true;
    save.textContent = 'Saving…';
});

// Desktop only: the Tauri app lets this page open a native folder picker and
// show a folder in Finder. In a browser these buttons stay hidden, and a
// folder can still be added by typing its path.
type TauriInternals = { invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> };
const tauri = (window as unknown as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;

if (tauri) {
    document.querySelectorAll<HTMLElement>('.desktop-only').forEach((element) => (element.hidden = false));

    document.querySelectorAll<HTMLButtonElement>('[data-reveal]').forEach((button) =>
        button.addEventListener('click', () => {
            tauri.invoke('show_folder', { path: button.dataset.reveal }).catch(() => {
                showError('That folder couldn’t be shown in Finder.');
            });
        }),
    );

    document.getElementById('choose-folder')?.addEventListener('click', async () => {
        const path = await tauri.invoke<string | null>('pick_tile_folder').catch(() => null);
        if (!path) return;
        const field = document.getElementById('folder-path') as HTMLInputElement;
        field.value = path;
        (document.getElementById('add-folder-form') as HTMLFormElement).submit();
    });
}
