# Brand

| File | What |
| --- | --- |
| `rsplayspace-logo.svg` | The logo tile (source of truth): your room's floor, and the playspace lifted and shifted off it with you at its centre, on the black tile RSOverlay uses too. |
| `rsplayspace-logo-1024.png` | The tile rendered at 1024 px (store art). |
| `crates/rsp-app/assets/icon.png` | The tile at 256 px: RSPlayspace's icon in the SteamVR dashboard. |
| `crates/rsp-app/icons/brand.svg` | The same mark in white for the app (tinted at runtime), next to the wordmark. |

Regenerate the PNGs after editing the SVG (resvg 0.38, the renderer the
app uses):

```sh
resvg -w 1024 docs/brand/rsplayspace-logo.svg docs/brand/rsplayspace-logo-1024.png
resvg -w 256 docs/brand/rsplayspace-logo.svg crates/rsp-app/assets/icon.png
```
