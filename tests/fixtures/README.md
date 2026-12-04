# Test fixtures

| File | What it is | Source and license |
| --- | --- | --- |
| `firenze.pmtiles` | The known-good archive for the proof of concept: a 6.6 MB Protomaps basemap extract of Florence, Italy. Vector tiles (MVT), zoom 0–15, basemap schema 3.7.1. | [`spec/v3/protomaps(vector)ODbL_firenze.pmtiles`](https://github.com/protomaps/PMTiles/tree/main/spec/v3) in the PMTiles repository. Data © OpenStreetMap contributors, [ODbL](https://opendatacommons.org/licenses/odbl/). |
| `not-an-archive.pmtiles` | A text file with a `.pmtiles` name, for the rejection check | Written for these tests |

Both builds import `firenze.pmtiles` for the acceptance demo. The map renders it with the `@protomaps/basemaps` light style and the glyphs and sprites in `public/map-assets`.
