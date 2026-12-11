"""HEAD reports the representation length while a gzip GET reports the encoded length."""
from contextlib import closing
import gzip
from http.client import HTTPConnection
from pathlib import Path

from tools.harness import server


def test_head_content_length(engine):
    with server(engine, Path(__file__).with_name('head_content_length.php')) as (port, _):
        with closing(HTTPConnection('127.0.0.1', port, timeout=5)) as client:
            client.request('HEAD', '/', headers={'Accept-Encoding': 'gzip'})
            head = client.getresponse()
            assert head.status == 200
            assert head.getheader('Content-Length') == '256'
            assert head.getheader('Content-Encoding') is None
            assert head.read() == b''

            client.request('GET', '/', headers={'Accept-Encoding': 'gzip'})
            get = client.getresponse()
            assert get.status == 200
            assert get.getheader('Content-Encoding') == 'gzip'
            body = get.read()
            assert get.getheader('Content-Length') == str(len(body))
            assert gzip.decompress(body) == b'x' * 256
