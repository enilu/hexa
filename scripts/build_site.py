"""Build Hexa's static GitHub Pages site with Python's standard library only."""
from pathlib import Path
from datetime import datetime
from html import escape
from string import Template
import argparse
import json
import re
import shutil

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'website'
SITE_URL = 'https://blog.enilu.cn/hexa/'
REPOSITORY = 'https://github.com/enilu/hexa'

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


def date_label(value):
    parsed = datetime.fromisoformat(value.replace('Z', '+00:00'))
    return f'{parsed:%B} {parsed.day}, {parsed.year}'


def inline(value):
    return re.sub(r'`([^`]+)`', r'<code>\1</code>', escape(value))


def changelog(releases):
    text = (ROOT / 'CHANGELOG.md').read_text(encoding='utf-8')
    output = []
    titles = {'0.4.0': 'A new name. A wider welcome.', '0.3.0': 'Meet Hexa.',
              '0.2.0': 'A native Windows experience.', '0.1.0': 'The first little vault.'}
    for section in re.split(r'^## ', text, flags=re.MULTILINE)[1:]:
        heading, _, body = section.partition('\n')
        match = re.match(r'(\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?)\b', heading)
        if not match:
            continue
        version = match.group(1)
        released = releases.get(version)
        if released:
            when = date_label(released['published_at'])
            badge = '<span class="tag tag-preview">Preview</span>' if released['prerelease'] else '<span class="tag tag-preview">Release</span>'
            link = f'<a class="text-link" href="{escape(released["html_url"], quote=True)}">Release notes on GitHub</a>'
        else:
            when = 'Earlier development'
            badge = link = ''
        bullets = ''.join(f'<li>{inline(line[2:])}</li>' for line in body.splitlines() if line.startswith('- '))
        title = escape(titles.get(version, 'What changed.'))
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
    context = {f'{name}_icon': icon(name) for name in PATHS}
    context.update(version=escape(version), release_status='Preview release' if release['prerelease'] else 'Stable release',
                   release_date=date_label(release['published_at']), release_url=escape(release['html_url'], quote=True),
                   checksums_url=escape(checksums['browser_download_url'], quote=True), changes=changelog(releases))
    for platform, item in [('windows', windows), ('android', android)]:
        context.update({f'{platform}_url': escape(item['browser_download_url'], quote=True),
                        f'{platform}_name': escape(item['name']), f'{platform}_size': f'{item["size"] / 1048576:.2f} MiB',
                        f'{platform}_sha256': item['digest'].removeprefix('sha256:')})
    context['release_maturity_note'] = 'This is a preview release with limited physical-device testing. ' if release['prerelease'] else ''
    layout = Template((SOURCE / 'layout.html').read_text(encoding='utf-8'))
    routes = [('home', '', 'Hexa — Your passwords. Only on your devices.', 'A small, fully offline password vault for Windows and Android. No account, no cloud, no subscription.'),
              ('changelog', 'changelog/', 'Changelog — Hexa', 'Follow Hexa\'s release history: new features, native apps and multilingual improvements.'),
              ('download', 'download/', 'Download — Hexa', 'Download Hexa for Windows and Android. Signed Android APK, Windows installer and verified SHA-256 checksums.')]
    for name, route, title, description in routes:
        base = '../' if route else './'
        links = []
        for nav_name, nav_route, label in [('home', '', 'Home'), ('changelog', 'changelog/', 'Changelog'), ('download', 'download/', 'Download')]:
            current = ' aria-current="page"' if nav_name == name else ''
            links.append(f'<a href="{base}{nav_route}"{current}>{label}</a>')
        content = Template((SOURCE / f'{name}.html').read_text(encoding='utf-8')).substitute(context)
        rendered = layout.substitute(context, title=escape(title), description=escape(description, quote=True),
                                     canonical=SITE_URL + route, base=base, baseassets=base + 'assets',
                                     navigation=''.join(links), content=content)
        destination = output / route / 'index.html'
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(rendered, encoding='utf-8')
    assets = output / 'assets'
    assets.mkdir(parents=True, exist_ok=True)
    for path in (SOURCE / 'static').iterdir():
        if path.is_file():
            shutil.copy2(path, assets / path.name)
    shutil.copy2(ROOT / 'docs/assets/windows-en.png', assets / 'windows.png')
    (output / '.nojekyll').write_text('', encoding='utf-8')
    not_found = '<section class="page-hero container"><p class="eyebrow">A wrong turn</p><h1>Nothing tucked away here.</h1><p>This page could not be found.</p><a class="button button-primary" href="/hexa/">Back to Hexa</a></section>'
    (output / '404.html').write_text(layout.substitute(context, title='Page not found — Hexa', description='Return to Hexa.',
        canonical=SITE_URL, base='/hexa/', baseassets='/hexa/assets', navigation='<a href="/hexa/">Home</a><a href="/hexa/changelog/">Changelog</a><a href="/hexa/download/">Download</a>', content=not_found), encoding='utf-8')
    print(f'Built three English pages for {release["tag_name"]}: {output}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=ROOT / 'dist/site')
    parser.add_argument('--release-data', type=Path, default=SOURCE / 'release.json')
    args = parser.parse_args()
    build(args.output, args.release_data)


if __name__ == '__main__':
    main()
