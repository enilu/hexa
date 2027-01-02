"""Build Hexa's static GitHub Pages site with Python's standard library only."""
from pathlib import Path
from datetime import datetime
from html import escape
from html import unescape
from string import Template
import argparse
import json
import re
import shutil

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'website'
SITE_URL = 'https://hexa.microapp.store/'
REPOSITORY = 'https://github.com/enilu/hexa'
LANGUAGES = {'en': ('', 'English', 'EN'), 'zh-CN': ('zh-CN/', '简体中文', '中文'), 'ja': ('ja/', '日本語', 'JA')}


def load_catalogs():
    catalogs = {lang: json.loads((SOURCE / 'locales' / f'{lang}.json').read_text(encoding='utf-8')) for lang in LANGUAGES}
    for lang, catalog in catalogs.items():
        if catalog.keys() != catalogs['en'].keys():
            raise ValueError(f'Incomplete website catalog: {lang}')
        for key, value in catalog.items():
            if not value.strip() or re.findall(r'\$\w+', key) != re.findall(r'\$\w+', value):
                raise ValueError(f'Invalid translation/placeholders: {lang}: {key}')
    return catalogs


CATALOGS = load_catalogs()


def tr(value, language):
    return CATALOGS[language][value]


def translate_html(source, language):
    """Translate source text/accessible labels before expanding trusted template values."""
    def replace(match):
        value = match.group(1)
        text = unescape(value.strip())
        if text in CATALOGS[language]:
            translated = escape(tr(text, language), quote=True)
            return match.group(0).replace(value, value.replace(value.strip(), translated), 1)
        return match.group(0)
    source = re.sub(r'>([^<>]+)<', replace, source)
    return re.sub(r'(?:alt|aria-label)="([^"]+)"', replace, source)


def ecosystem_links(language):
    mp_base = 'https://microapp.store/' if language == 'en' else ('https://microapp.store/zh-CN/' if language == 'zh-CN' else 'https://microapp.store/ja/')
    blog_base = 'https://blog.enilu.cn/' if language == 'zh-CN' else 'https://blog.enilu.cn/en/'
    return f'<a href="{mp_base}">Microapp Store</a><a href="{blog_base}">Blog</a>'


def language_context(language, route):
    prefix, label, code = LANGUAGES[language]
    links, alternates = [], []
    for lang, (other_prefix, other_label, _) in LANGUAGES.items():
        url = '/' + other_prefix + route
        current = ' aria-current="true"' if lang == language else ''
        links.append(f'<a href="{url}" lang="{lang}" hreflang="{lang}"{current}>{other_label}</a>')
        alternates.append(f'<link rel="alternate" hreflang="{lang}" href="{SITE_URL}{other_prefix}{route}">')
    alternates.append(f'<link rel="alternate" hreflang="x-default" href="{SITE_URL}{route}">')
    return dict(cross_links=ecosystem_links(language),language=language, language_name=label, language_code=code, og_locale={'en': 'en_US', 'zh-CN': 'zh_CN', 'ja': 'ja_JP'}[language],
                language_label=tr('Language', language), language_links=''.join(links),
                alternates='\n  '.join(alternates),
                language_icon='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M2 5h12M7 2v3m-2 3 6 6M4 14l6-6 2-3m2 17 5-12 5 12m-8-4h6"/></svg>')

PATHS = {
    'shield': '<path d="m12 3-8 3v6c0 5 8 9 8 9s8-4 8-9V6l-8-3Z"/><path d="m8 12 3 3 5-6"/>',
    'lock': '<rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3"/>',
    'search': '<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4 4"/>',
    'settings': '<path d="m9 3-1 3-3 1-2 3 2 2-1 3 2 3 3-1 3 3 3-2 1-3 3-1 2-3-2-2 1-3-3-2-3 1-2-2Z"/><circle cx="12" cy="12" r="3"/>',
    'vault': '<rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="12" cy="12" r="4"/><path d="M12 7v3m0 4v3m-5-5h3m4 0h3"/>',
    'layers': '<path d="m12 3 10 5-10 5L2 8l10-5Zm-9 9 9 5 9-5M3 16l9 5 9-5"/>',
    'file': '<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8l-6-6Z"/><path d="M14 2v6h6M8 13h8m-8 4h5"/>',
    'download': '<path d="M12 3v12m-5-5 5 5 5-5M4 16v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4"/>',
    'windows': '<path d="M2 3h9v9H2zm11 0h9v9h-9zM2 14h9v9H2zm11 0h9v9h-9z" fill="currentColor" stroke="none" transform="translate(0 -1)"/>',
    'android': '<path d="M4 11a8 8 0 0 1 16 0v1H4v-1Zm2-8 2 3m10-3-2 3M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4M2 15v4m20-4v4M8 21v2m8-2v2"/><circle cx="8.5" cy="9" r=".6"/><circle cx="15.5" cy="9" r=".6"/>',
    'github': '<path d="M9 19c-4 1-4-2-6-2m12 5v-4a3.5 3.5 0 0 0-1-2.7c3.3-.4 6.7-1.6 6.7-7.3A5.8 5.8 0 0 0 19 4a5.4 5.4 0 0 0-.1-4s-1.3-.4-4.2 1.6a14 14 0 0 0-7.4 0C4.4-.4 3.1 0 3.1 0A5.4 5.4 0 0 0 3 4a5.8 5.8 0 0 0-1.7 4c0 5.7 3.4 6.9 6.7 7.3A3.5 3.5 0 0 0 7 18v4" transform="translate(1 1) scale(.91)"/>',
}


def icon(name):
    return f'<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">{PATHS[name]}</svg>'


def load_releases(path):
    data = json.loads(path.read_text(encoding='utf-8-sig'))
    if isinstance(data, dict):
        data = [data]
    releases = [item for item in data if not item.get('draft') and item.get('published_at')]
    if not releases:
        raise ValueError('No published release found; cannot offer unverified downloads')
    stable = [item for item in releases if not item['prerelease']]
    release = max(stable or releases, key=lambda item: item['published_at'])
    tag = release['tag_name']
    if not re.fullmatch(r'v\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?', tag):
        raise ValueError('Unsupported release tag')
    if release['html_url'] != f'{REPOSITORY}/releases/tag/{tag}':
        raise ValueError('Release does not belong to this repository')
    return release, {item['tag_name'].removeprefix('v'): item for item in releases}


def asset(release, name):
    matches = [item for item in release['assets'] if item['name'] == name]
    if len(matches) != 1:
        raise ValueError(f'Missing or duplicate release asset: {name}')
    item = matches[0]
    expected = f"{REPOSITORY}/releases/download/{release['tag_name']}/{name}"
    if item['browser_download_url'] != expected or item['size'] <= 0 or item.get('state', 'uploaded') != 'uploaded':
        raise ValueError(f'Invalid release download: {name}')
    if not re.fullmatch(r'sha256:[a-f0-9]{64}', item.get('digest', '')):
        raise ValueError(f'Missing SHA-256 digest: {name}')
    return item


def date_label(value, language='en'):
    parsed = datetime.fromisoformat(value.replace('Z', '+00:00'))
    if language == 'zh-CN':
        return f'{parsed.year}年{parsed.month}月{parsed.day}日'
    if language == 'ja':
        return f'{parsed.year}年{parsed.month}月{parsed.day}日'
    return f'{parsed:%B} {parsed.day}, {parsed.year}'


def inline(value):
    return re.sub(r'`([^`]+)`', r'<code>\1</code>', escape(value))


def changelog(releases, language):
    text = (ROOT / 'CHANGELOG.md').read_text(encoding='utf-8')
    output = []
    titles = {'0.2.0': 'Tags, sorting and better Windows window sizing.', '0.1.1': 'More reliable Windows backups.', '0.1.0': 'The first stable release.'}
    for section in re.split(r'^## ', text, flags=re.MULTILINE)[1:]:
        heading, _, body = section.partition('\n')
        match = re.match(r'(\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?)\b', heading)
        if not match:
            continue
        version = match.group(1)
        released = releases.get(version)
        if released:
            when = date_label(released['published_at'], language)
            badge = '<span class="tag tag-preview">' + tr('Preview' if released['prerelease'] else 'Release', language) + '</span>'
            link = f'<a class="text-link" href="{escape(released["html_url"], quote=True)}">{tr("Release notes on GitHub", language)}</a>'
        else:
            when = tr('Earlier development', language)
            badge = link = ''
        bullets = ''.join(f'<li>{inline(tr(line[2:], language))}</li>' for line in body.splitlines() if line.startswith('- '))
        title = escape(tr(titles.get(version, 'What changed.'), language))
        output.append(f'<article class="change-entry" id="v{version}"><div class="change-meta"><h2>v{version}</h2>{badge}<span class="change-date">{escape(when)}</span></div><div class="change-description"><h3>{title}</h3><ul>{bullets}</ul>{link}</div></article>')
    if not output:
        raise ValueError('No changelog entries found')
    return '\n'.join(output)


def build(output, release_path):
    output = output.resolve()
    if not output.is_relative_to(ROOT / 'dist'):
        raise ValueError('Site output must be inside this repository\'s ignored dist directory')
    release, releases = load_releases(release_path)
    version = release['tag_name'].removeprefix('v')
    windows = asset(release, f'Hexa-Setup-{version}-x64.exe')
    android = asset(release, f'Hexa-Android-{version}.apk')
    checksums = asset(release, 'SHA256SUMS.txt')
    for language in LANGUAGES:
        build_language(output, release, releases, windows, android, checksums, language)
    assets = output / 'assets'
    assets.mkdir(parents=True, exist_ok=True)
    for path in (SOURCE / 'static').iterdir():
        if path.is_file():
            shutil.copy2(path, assets / path.name)
    for language in LANGUAGES:
        shutil.copy2(ROOT / f'docs/assets/windows-{language}.png', assets / f'windows-{language}.png')
    shutil.copy2(ROOT / 'docs/assets/windows-en.png', assets / 'windows.png')
    (output / '.nojekyll').write_text('', encoding='utf-8')
    print(f'Built nine localized pages and three 404 pages for {release["tag_name"]}: {output}')


def build_language(output, release, releases, windows, android, checksums, language):
    version = release['tag_name'].removeprefix('v')
    prefix = LANGUAGES[language][0]
    context = {f'{name}_icon': icon(name) for name in PATHS}
    context.update(version=escape(version), release_status=tr('Preview release' if release['prerelease'] else 'Stable release', language),
                   release_date=date_label(release['published_at'], language), release_url=escape(release['html_url'], quote=True),
                   checksums_url=escape(checksums['browser_download_url'], quote=True), changes=changelog(releases, language))
    context['current_changes_url'] = f'changelog/#v{version}' if f'id="v{version}"' in context['changes'] else escape(release['html_url'], quote=True)
    for platform, item in [('windows', windows), ('android', android)]:
        context.update({f'{platform}_url': escape(item['browser_download_url'], quote=True),
                        f'{platform}_name': escape(item['name']), f'{platform}_size': f'{item["size"] / 1048576:.2f} MiB',
                        f'{platform}_sha256': item['digest'].removeprefix('sha256:')})
    context['release_maturity_note'] = tr('This is a preview release with limited physical-device testing. ', language) if release['prerelease'] else ''
    layout = Template(translate_html((SOURCE / 'layout.html').read_text(encoding='utf-8'), language))
    routes = [('home', '', 'Hexa — Your passwords. Only on your devices.', 'A small, fully offline password vault for Windows and Android. No account, no cloud, no subscription.'),
              ('changelog', 'changelog/', 'Changelog — Hexa', 'Follow Hexa\'s release history: new features, native apps and multilingual improvements.'),
              ('download', 'download/', 'Download — Hexa', 'Download Hexa for Windows and Android. Signed Android APK, Windows installer and verified SHA-256 checksums.')]
    for name, route, title, description in routes:
        base = '../' if route else './'
        links = []
        for nav_name, nav_route, label in [('home', '', 'Home'), ('changelog', 'changelog/', 'Changelog'), ('download', 'download/', 'Download')]:
            current = ' aria-current="page"' if nav_name == name else ''
            links.append(f'<a href="{base}{nav_route}"{current}>{tr(label, language)}</a>')
        localized = language_context(language, route)
        content = Template(translate_html((SOURCE / f'{name}.html').read_text(encoding='utf-8'), language)).substitute(context, **localized)
        rendered = layout.substitute(context, **localized, title=escape(tr(title, language)), description=escape(tr(description, language), quote=True),
                                     canonical=SITE_URL + prefix + route, base=base, baseassets='/assets',
                                     navigation=''.join(links), content=content)
        destination = output / prefix / route / 'index.html'
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(rendered, encoding='utf-8')
    not_found = translate_html('<section class="page-hero container"><p class="eyebrow">A wrong turn</p><h1>Nothing tucked away here.</h1><p>This page could not be found.</p><a class="button button-primary" href="/' + prefix + '">Back to Hexa</a></section>', language)
    navigation = ''.join(f'<a href="/{prefix}{route}">{tr(label, language)}</a>' for route, label in [('', 'Home'), ('changelog/', 'Changelog'), ('download/', 'Download')])
    (output / prefix / '404.html').write_text(layout.substitute(context, **language_context(language, '404.html'), title=tr('Page not found — Hexa', language), description=tr('Return to Hexa.', language),
        canonical=SITE_URL + prefix, base='/' + prefix, baseassets='/assets', navigation=navigation, content=not_found), encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=ROOT / 'dist/site')
    parser.add_argument('--release-data', type=Path, default=SOURCE / 'release.json')
    args = parser.parse_args()
    build(args.output, args.release_data)


if __name__ == '__main__':
    main()
