# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d49688e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,014 | 15,744 | 0.8901× | 0.89× | ✅ |
| echo-1k | 17,063 | 18,706 | 0.9121× | 0.91× | ✅ |
| json | 22,255 | 23,582 | 0.9437× | 0.95× | ✅ |
| service-health | 16,632 | 18,355 | 0.9061× | 0.91× | ✅ |
| websocket | 6,994 | 8,479 | 0.8249× | 0.82× | ✅ |
| timer | 206,056 | 327,513 | 0.6292× | 0.63× | ✅ |
| app | 130,398 | 141,591 | 0.9209× | 0.92× | ✅ |
| http2 | 19,947 | 21,351 | 0.9343× | 0.92× | ✅ |
| table | 222,580 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,221 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,088 | 33,520 | 0.9871× | 0.98× | ✅ |
| mysql | 50,847 | 52,295 | 0.9723× | 0.97× | ✅ |
| http-client | 35,589 | 37,711 | 0.9437× | 0.93× | ✅ |
| gzip | 194,601 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,593 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,887 | 109,369 | 0.9773× | 0.98× | ✅ |
| wss | 102,132 | 105,253 | 0.9703× | 0.97× | ✅ |
| atomic | 51,142 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,046 | 17,839 | 0.8995× | 0.89× | ✅ |
| http2-concurrent | 360,687 | 422,098 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,011 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,416 | 0.6551× | 0.65× | ✅ |
| upload | 417,562 | 1,260,672 | 0.3312× | 0.34× | ✅ |
| static | 33,334 | 64,854 | 0.5140× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,246 | 21,785 | 0.9294× | 0.93× | ✅ |
| pgsql | 23,293 | 25,374 | 0.9180× | 0.92× | ✅ |
| sqlite | 23,890 | 25,891 | 0.9227× | 0.92× | ✅ |
| curl | 84,412 | 87,850 | 0.9609× | 0.96× | ✅ |
| dns | 231,840 | 235,076 | 0.9862× | 0.99× | ✅ |
| file | 110,144 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
