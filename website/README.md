# Hexa website

Public site: https://hexa.microapp.store/

Home, Changelog and Download are available in English, Simplified Chinese and Japanese. English is the default at `/`; Chinese uses `/zh-CN/` and Japanese uses `/ja/`. The header language menu keeps visitors on the corresponding page. It uses a native HTML disclosure and links, with no automatic browser-language redirect or stored preference.

The source is HTML/CSS with a Python standard-library builder. There is no JavaScript, client-side API fetch, analytics, external font service or password form. This is a public product site; the native vault applications remain entirely offline.

```powershell
python scripts/build_site.py
python scripts/check_site.py
python -m http.server 8000 --directory dist/site
```

The generated site lives in ignored `dist/site/`. Never publish the repository root, local vaults, signing keys, app build outputs or verification reports as Pages content.

- Edit the layout/pages and local CSS under `website/`.
- English templates are shared across languages. Maintain matching catalogs under `website/locales/`; keys are the original English text, including placeholders. The builder checks catalog keys and placeholders, and requires translations for changelog entries. Update all three catalogs when changing source text.
- Each translated page has its own canonical URL, reciprocal `hreflang` links and an English `x-default`. Screenshots use the matching app language. GitHub Pages serves the English root `404.html` for unknown URLs; translated 404 pages are also generated at `/zh-CN/404.html` and `/ja/404.html`.
- The Changelog page reads the root [CHANGELOG.md](../CHANGELOG.md). Versions without a known public release are shown as earlier development.
- [release.json](release.json) is a small checked-in snapshot for offline local builds. It contains only public release metadata, not the packages themselves. Refresh it when maintaining the local preview for a new version.
- The Pages workflow fetches current published releases during its build, then passes that JSON to `scripts/build_site.py --release-data`. It prefers the newest stable release, or the newest preview if no stable release exists; this handles the initial preview without relying on GitHub's stable-only `/releases/latest` endpoint.
- Only the Windows installer, signed Android APK and checksum asset are offered. Names, repository URLs, sizes and SHA-256 digests are validated before generating download links.
- Pushes to website-related paths, published/edited releases and manual workflow dispatches rebuild the site. Pull requests build/check without deploying. Builds upload only the validated `dist/site` directory; deployment uses GitHub Pages Actions, with no generated-site commit or extra hosting service.

Screenshots under `docs/assets/` are from Hexa with fictional demonstration records. The small Android illustration is HTML/CSS and is identified as an illustration in the page caption.
