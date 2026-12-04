# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,347 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,018 | 8,502 | 0.8255× | 0.82× | ✅ |
| timer | 206,019 | 328,437 | 0.6273× | 0.63× | ✅ |
| app | 130,605 | 141,713 | 0.9216× | 0.92× | ✅ |
| http2 | 19,955 | 21,369 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,056 | 33,463 | 0.9878× | 0.98× | ✅ |
| mysql | 50,848 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,604 | 37,702 | 0.9443× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,592 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,362 | 0.5082× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,549 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,873 | 109,308 | 0.9777× | 0.98× | ✅ |
| wss | 102,106 | 105,220 | 0.9704× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,027 | 17,793 | 0.9008× | 0.89× | ✅ |
| http2-concurrent | 358,414 | 419,415 | 0.8546× | 0.85× | ✅ |
| websocket-64k | 84,920 | 159,942 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,334 | 0.6551× | 0.65× | ✅ |
| upload | 417,612 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,368 | 64,907 | 0.5141× | 0.52× | ✅ |
| client | 19,030 | 20,466 | 0.9298× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,317 | 25,380 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 87,836 | 0.9605× | 0.96× | ✅ |
| dns | 231,593 | 234,892 | 0.9860× | 0.99× | ✅ |
| file | 110,158 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
