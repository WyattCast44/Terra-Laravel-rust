# Map style assets

The PMTiles style loads these from the app's own origin, so the map renders with no external requests, including in the offline desktop build.

| Path | Contents | Source and license |
| --- | --- | --- |
| `fonts/Noto Sans {Regular,Medium,Italic}/*.pbf` | Glyph ranges 0–65535 for the three fonts the Protomaps style uses | [protomaps/basemaps-assets](https://github.com/protomaps/basemaps-assets) `fonts/`. Noto Sans, [SIL Open Font License](fonts/OFL.txt). |
| `sprites/light{,@2x}.{json,png}` | The light theme's icon sprites for `protomaps-themes-base` 3.x | [protomaps/basemaps-assets](https://github.com/protomaps/basemaps-assets) `sprites/v3/`, derived from the MIT-licensed [tangrams/icons](https://github.com/tangrams/icons/blob/master/LICENSE.md). |
