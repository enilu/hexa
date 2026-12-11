"""Validate static Pages output, local navigation and absence of runtime scripts."""
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit
import argparse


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

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == 'html': self.language = attrs.get('lang')
        if tag == 'h1': self.headings += 1
        if tag == 'main': self.main += 1
        if tag in {'script', 'iframe'}: self.scripts += 1
        if tag == 'input' and attrs.get('type') == 'password': self.passwords += 1
        if 'id' in attrs: self.ids.add(attrs['id'])
        if tag in {'a', 'link'} and attrs.get('href'): self.links.append(attrs['href'])
        if tag == 'img' and attrs.get('src'):
            assert 'alt' in attrs, 'Image missing alternative text'
            self.links.append(attrs['src'])


def check(root):
    root = root.resolve()
    expected = {'index.html', 'changelog/index.html', 'download/index.html', '404.html',
                '.nojekyll', 'assets/style.css', 'assets/logo.svg', 'assets/windows.png'}
    actual = {p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()}
    assert actual == expected, f'Unexpected/missing published files: {actual ^ expected}'
    parsed = {}
    for path in root.rglob('*.html'):
        parser = Page()
        parser.feed(path.read_text(encoding='utf-8'))
        assert parser.language == 'en' and parser.headings == 1 and parser.main == 1, path
        assert parser.scripts == 0 and parser.passwords == 0, path
        parsed[path] = parser
    for path, page in parsed.items():
        for link in page.links:
            url = urlsplit(link)
            if url.scheme:
                assert url.scheme == 'https', f'Insecure URL: {link}'
                continue
            assert not url.netloc, f'External protocol-relative URL: {link}'
            raw = unquote(url.path)
            if raw.startswith('/hexa/'):
                target = (root / raw.removeprefix('/hexa/')).resolve()
            else:
                assert not raw.startswith('/'), f'Broken project subpath: {link}'
                target = (path.parent / raw).resolve() if raw else path
            assert target.is_relative_to(root), f'Link escapes published site: {link}'
            if target.is_dir(): target /= 'index.html'
            assert target.is_file(), f'Missing local destination in {path.name}: {link}'
            if url.fragment and target in parsed:
                assert unquote(url.fragment) in parsed[target].ids, f'Missing anchor: {link}'
    css = (root / 'assets/style.css').read_text(encoding='utf-8')
    assert '@import' not in css and 'url(http' not in css
    print('PASS: three pages, custom 404, local assets/anchors, HTTPS links, English markup, no runtime JS or password collection')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, nargs='?', default=Path(__file__).resolve().parents[1] / 'dist/site')
    check(parser.parse_args().directory)
