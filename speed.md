# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,031 | 15,796 | 0.8883× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,757 | 0.9109× | 0.91× | ✅ |
| json | 22,280 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 7,017 | 8,505 | 0.8251× | 0.82× | ✅ |
| timer | 206,076 | 327,543 | 0.6292× | 0.63× | ✅ |
| app | 130,411 | 141,450 | 0.9220× | 0.92× | ✅ |
| http2 | 19,946 | 21,351 | 0.9342× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,089 | 33,521 | 0.9871× | 0.98× | ✅ |
| mysql | 50,849 | 52,291 | 0.9724× | 0.97× | ✅ |
| http-client | 35,596 | 37,713 | 0.9439× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,746 | 8,136 | 0.9520× | 0.95× | ✅ |
| connect | 18,595 | 20,593 | 0.9030× | 0.89× | ✅ |
| https | 106,893 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,134 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,700 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,051 | 17,839 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 361,093 | 422,106 | 0.8555× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,419 | 0.6550× | 0.65× | ✅ |
| upload | 417,577 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,382 | 64,901 | 0.5143× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,283 | 25,375 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,886 | 25,876 | 0.9231× | 0.92× | ✅ |
| curl | 84,403 | 87,868 | 0.9606× | 0.96× | ✅ |
| dns | 230,929 | 234,286 | 0.9857× | 0.99× | ✅ |
| file | 110,143 | 139,665 | 0.7886× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
