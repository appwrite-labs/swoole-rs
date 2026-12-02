# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `321fb6c` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,018 | 15,795 | 0.8875× | 0.89× | ✅ |
| echo-1k | 17,076 | 18,762 | 0.9102× | 0.91× | ✅ |
| json | 22,339 | 23,703 | 0.9425× | 0.95× | ✅ |
| service-health | 16,625 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 6,997 | 8,498 | 0.8234× | 0.81× | ✅ |
| timer | 206,006 | 328,311 | 0.6275× | 0.63× | ✅ |
| app | 130,581 | 141,804 | 0.9209× | 0.92× | ✅ |
| http2 | 19,971 | 21,366 | 0.9347× | 0.92× | ✅ |
| table | 224,181 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,222 | 101,626 | 0.9075× | 0.9× | ✅ |
| task | 33,048 | 33,463 | 0.9876× | 0.98× | ✅ |
| mysql | 50,838 | 52,164 | 0.9746× | 0.97× | ✅ |
| http-client | 35,577 | 37,698 | 0.9437× | 0.93× | ✅ |
| gzip | 194,459 | 197,420 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,092 | 181,592 | 0.9917× | 0.99× | ✅ |
| tcp-length | 4,792 | 4,923 | 0.9735× | 0.96× | ✅ |
| tcp-eof | 5,264 | 10,365 | 0.5079× | 0.5× | ✅ |
| udp | 7,716 | 8,114 | 0.9510× | 0.95× | ✅ |
| connect | 18,656 | 20,601 | 0.9056× | 0.89× | ✅ |
| https | 106,895 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,108 | 105,233 | 0.9703× | 0.97× | ✅ |
| atomic | 51,143 | 51,706 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,038 | 17,839 | 0.8991× | 0.89× | ✅ |
| http2-concurrent | 360,908 | 422,450 | 0.8543× | 0.85× | ✅ |
| websocket-64k | 90,329 | 160,003 | 0.5645× | 0.57× | ✅ |
| websocket-fragmented | 11,421 | 17,410 | 0.6560× | 0.65× | ✅ |
| upload | 417,654 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,487 | 64,892 | 0.5160× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9296× | 0.93× | ✅ |
| socket | 20,239 | 21,776 | 0.9294× | 0.93× | ✅ |
| pgsql | 23,317 | 25,383 | 0.9186× | 0.92× | ✅ |
| sqlite | 23,889 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,282 | 87,835 | 0.9595× | 0.96× | ✅ |
| dns | 231,119 | 234,534 | 0.9854× | 0.99× | ✅ |
| file | 110,124 | 140,059 | 0.7863× | 0.79× | ✅ |

Geometric mean 0.8413×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
