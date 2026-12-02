# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3e718dd` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,038 | 15,792 | 0.8889× | 0.89× | ✅ |
| echo-1k | 17,080 | 18,762 | 0.9103× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9429× | 0.95× | ✅ |
| service-health | 16,638 | 18,353 | 0.9066× | 0.91× | ✅ |
| websocket | 6,997 | 8,502 | 0.8230× | 0.81× | ✅ |
| timer | 205,952 | 328,275 | 0.6274× | 0.63× | ✅ |
| app | 131,000 | 141,697 | 0.9245× | 0.92× | ✅ |
| http2 | 19,974 | 21,365 | 0.9349× | 0.92× | ✅ |
| table | 224,190 | 247,154 | 0.9071× | 0.91× | ✅ |
| channel | 92,231 | 101,630 | 0.9075× | 0.9× | ✅ |
| task | 33,048 | 33,464 | 0.9876× | 0.98× | ✅ |
| mysql | 50,849 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,585 | 37,699 | 0.9439× | 0.93× | ✅ |
| gzip | 194,459 | 197,420 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,092 | 181,592 | 0.9917× | 0.99× | ✅ |
| tcp-length | 4,792 | 4,922 | 0.9737× | 0.96× | ✅ |
| tcp-eof | 5,264 | 10,362 | 0.5081× | 0.5× | ✅ |
| udp | 7,717 | 8,113 | 0.9512× | 0.95× | ✅ |
| connect | 18,665 | 20,601 | 0.9060× | 0.89× | ✅ |
| https | 106,895 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,108 | 105,239 | 0.9703× | 0.97× | ✅ |
| atomic | 51,148 | 51,709 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,038 | 17,836 | 0.8992× | 0.89× | ✅ |
| http2-concurrent | 360,411 | 422,450 | 0.8531× | 0.85× | ✅ |
| websocket-64k | 90,335 | 159,999 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,418 | 17,413 | 0.6557× | 0.65× | ✅ |
| upload | 417,644 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,516 | 64,950 | 0.5160× | 0.52× | ✅ |
| client | 19,035 | 20,469 | 0.9299× | 0.93× | ✅ |
| socket | 20,248 | 21,775 | 0.9299× | 0.93× | ✅ |
| pgsql | 23,313 | 25,377 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,960 | 25,914 | 0.9246× | 0.92× | ✅ |
| curl | 84,282 | 88,013 | 0.9576× | 0.96× | ✅ |
| dns | 231,223 | 234,468 | 0.9862× | 0.99× | ✅ |
| file | 111,818 | 140,059 | 0.7984× | 0.79× | ✅ |

Geometric mean 0.8419×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
