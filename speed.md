# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d49688e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,037 | 15,792 | 0.8889× | 0.89× | ✅ |
| echo-1k | 17,086 | 18,754 | 0.9111× | 0.91× | ✅ |
| json | 22,279 | 23,630 | 0.9428× | 0.95× | ✅ |
| service-health | 16,636 | 18,355 | 0.9063× | 0.91× | ✅ |
| websocket | 7,021 | 8,505 | 0.8255× | 0.82× | ✅ |
| timer | 206,019 | 327,541 | 0.6290× | 0.63× | ✅ |
| app | 130,410 | 141,406 | 0.9222× | 0.92× | ✅ |
| http2 | 19,943 | 21,351 | 0.9341× | 0.92× | ✅ |
| table | 222,580 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,221 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,084 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,847 | 52,291 | 0.9724× | 0.97× | ✅ |
| http-client | 35,595 | 37,711 | 0.9439× | 0.93× | ✅ |
| gzip | 194,601 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,590 | 20,593 | 0.9027× | 0.89× | ✅ |
| https | 106,887 | 109,370 | 0.9773× | 0.98× | ✅ |
| wss | 102,132 | 105,253 | 0.9703× | 0.97× | ✅ |
| atomic | 51,142 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,046 | 17,842 | 0.8994× | 0.89× | ✅ |
| http2-concurrent | 360,697 | 422,110 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,011 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,416 | 0.6552× | 0.65× | ✅ |
| upload | 417,562 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,298 | 64,818 | 0.5137× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,250 | 21,786 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,280 | 25,378 | 0.9173× | 0.92× | ✅ |
| sqlite | 23,882 | 25,891 | 0.9224× | 0.92× | ✅ |
| curl | 84,406 | 87,852 | 0.9608× | 0.96× | ✅ |
| dns | 231,289 | 234,635 | 0.9857× | 0.99× | ✅ |
| file | 110,141 | 139,668 | 0.7886× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
