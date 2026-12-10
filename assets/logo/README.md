# Köchel logo

| File | Use |
|---|---|
| `koechel-wordmark.svg` | Wordmark on light backgrounds |
| `koechel-wordmark-dark.svg` | Wordmark on dark backgrounds |
| `koechel-icon.svg` | App icon, 64 px and up |
| `koechel-icon-48.svg` | App icon around 48 px (larger dots) |
| `koechel-icon-24.svg` | App icon, 32 px and below (larger dots) |

All files are outlines: they need no font installed.

The wordmark is "Köchel" set in Fraunces, with the "o" turned 45° and the umlaut as two brass dots. The construction (axes, spacing, dot geometry) is in `tools/logo/build.py`.

Colours: green `#1F4D3A`, brass `#B8893B` (on light), ivory `#F6F2E8`, brass `#E2B862` (on dark), icon dots `#D4A54E`.

## Rebuilding

Download Fraunces (SIL Open Font License 1.1) from [Google Fonts](https://fonts.google.com/specimen/Fraunces) and pass the variable font from the zip to the script, which needs `fonttools` and `uharfbuzz`:

```sh
python3 tools/logo/build.py "Fraunces-VariableFont_SOFT,WONK,opsz,wght.ttf" assets/logo
```
