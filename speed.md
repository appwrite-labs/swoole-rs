# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8262× | 0.82× | ✅ |
| timer | 206,046 | 328,315 | 0.6276× | 0.63× | ✅ |
| app | 130,625 | 141,678 | 0.9220× | 0.92× | ✅ |
| http2 | 19,949 | 21,365 | 0.9337× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,053 | 33,461 | 0.9878× | 0.98× | ✅ |
| mysql | 50,851 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,600 | 37,702 | 0.9443× | 0.93× | ✅ |
| gzip | 194,473 | 197,424 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,151 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,362 | 0.5082× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,550 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,873 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,210 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,706 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,023 | 17,793 | 0.9005× | 0.89× | ✅ |
| http2-concurrent | 358,445 | 419,411 | 0.8546× | 0.85× | ✅ |
| websocket-64k | 84,919 | 159,942 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,334 | 0.6553× | 0.65× | ✅ |
| upload | 417,612 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,292 | 64,802 | 0.5137× | 0.52× | ✅ |
| client | 19,026 | 20,469 | 0.9295× | 0.93× | ✅ |
| socket | 20,233 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,326 | 25,378 | 0.9192× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,373 | 88,011 | 0.9587× | 0.96× | ✅ |
| dns | 231,583 | 234,479 | 0.9876× | 0.99× | ✅ |
| file | 110,167 | 140,059 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
