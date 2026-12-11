"""Validate static Pages output, local navigation and absence of runtime scripts."""
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit
import argparse
import re
from build_site import LANGUAGES, SITE_URL


class Page(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.links = []
        self.ids = set()
        self.headings = 0
        self.main = 0
        self.language = None
        self.scripts = 0
        self.passwords = 0
        self.alternates = {}
        self.canonical = None
        self.language_links = {}

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == 'html': self.language = attrs.get('lang')
        if tag == 'h1': self.headings += 1
        if tag == 'main': self.main += 1
        if tag in {'script', 'iframe'}: self.scripts += 1
        if tag == 'input' and attrs.get('type') == 'password': self.passwords += 1
        if tag == 'link' and attrs.get('rel') == 'alternate': self.alternates[attrs.get('hreflang')] = attrs.get('href')
        if tag == 'link' and attrs.get('rel') == 'canonical': self.canonical = attrs.get('href')
        if tag == 'a' and attrs.get('hreflang'): self.language_links[attrs['hreflang']] = attrs.get('href')
        if 'id' in attrs: self.ids.add(attrs['id'])
        if tag in {'a', 'link'} and attrs.get('href'): self.links.append(attrs['href'])
        if tag == 'img' and attrs.get('src'):
            assert 'alt' in attrs, 'Image missing alternative text'
            self.links.append(attrs['src'])


def check(root):
    root = root.resolve()
    expected = {'.nojekyll', 'assets/style.css', 'assets/logo.svg', 'assets/windows.png'}
    for lang, (prefix, _, _) in LANGUAGES.items():
        expected.update(prefix + name for name in ['index.html', 'changelog/index.html', 'download/index.html', '404.html'])
        expected.add(f'assets/windows-{lang}.png')
    actual = {p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()}
    assert actual == expected, f'Unexpected/missing published files: {actual ^ expected}'
    parsed = {}
    for path in root.rglob('*.html'):
        parser = Page()
        source = path.read_text(encoding='utf-8')
        assert not re.search(r'\$[A-Za-z_]\w*', source), f'Unexpanded template: {path}'
        parser.feed(source)
        relative = path.relative_to(root).as_posix()
        language = next((lang for lang, (prefix, _, _) in LANGUAGES.items() if prefix and relative.startswith(prefix)), 'en')
        prefix = LANGUAGES[language][0]
        route = relative.removeprefix(prefix).removesuffix('index.html')
        assert parser.language == language and parser.headings == 1 and parser.main == 1, path
        assert parser.scripts == 0 and parser.passwords == 0, path
        assert parser.canonical == SITE_URL + (prefix if route == '404.html' else prefix + route), path
        assert parser.alternates == {**{lang: SITE_URL + p + route for lang, (p, _, _) in LANGUAGES.items()}, 'x-default': SITE_URL + route}, path
        assert parser.language_links == {lang: '/' + p + route for lang, (p, _, _) in LANGUAGES.items()}, path
        parsed[path] = parser
    for path, page in parsed.items():
        for link in page.links:
            url = urlsplit(link)
            if url.scheme:
                assert url.scheme == 'https', f'Insecure URL: {link}'
                continue
            assert not url.netloc, f'External protocol-relative URL: {link}'
            raw = unquote(url.path)
            if raw.startswith('/'):
                target = (root / raw.lstrip('/')).resolve()
            else:
                target = (path.parent / raw).resolve() if raw else path
            assert target.is_relative_to(root), f'Link escapes published site: {link}'
            if target.is_dir(): target /= 'index.html'
            assert target.is_file(), f'Missing local destination in {path.name}: {link}'
            if url.fragment and target in parsed:
                assert unquote(url.fragment) in parsed[target].ids, f'Missing anchor: {link}'
    css = (root / 'assets/style.css').read_text(encoding='utf-8')
    assert '@import' not in css and 'url(http' not in css
    print('PASS: nine localized pages, three 404 pages, same-page language switching, canonical/hreflang, assets/anchors, no runtime JS or password collection')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, nargs='?', default=Path(__file__).resolve().parents[1] / 'dist/site')
    check(parser.parse_args().directory)
