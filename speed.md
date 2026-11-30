# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a1f1384` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,957 | 15,792 | 0.8838× | 0.89× | ✅ |
| echo-1k | 17,026 | 18,762 | 0.9075× | 0.91× | ✅ |
| json | 22,287 | 23,703 | 0.9403× | 0.95× | ✅ |
| service-health | 16,565 | 18,349 | 0.9028× | 0.91× | ✅ |
| websocket | 6,904 | 8,502 | 0.8120× | 0.81× | ✅ |
| timer | 205,881 | 328,336 | 0.6270× | 0.63× | ✅ |
| app | 130,459 | 141,639 | 0.9211× | 0.92× | ✅ |
| http2 | 19,836 | 21,369 | 0.9283× | 0.92× | ✅ |
| table | 222,581 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,158 | 101,630 | 0.9068× | 0.9× | ✅ |
| task | 32,978 | 33,464 | 0.9854× | 0.98× | ✅ |
| mysql | 50,738 | 52,168 | 0.9726× | 0.97× | ✅ |
| http-client | 35,463 | 37,695 | 0.9408× | 0.93× | ✅ |
| gzip | 194,414 | 197,420 | 0.9848× | 0.99× | ✅ |
| websocket-deflate | 180,072 | 181,592 | 0.9916× | 0.99× | ✅ |
| tcp-length | 4,791 | 4,925 | 0.9728× | 0.96× | ✅ |
| tcp-eof | 5,240 | 10,362 | 0.5057× | 0.5× | ✅ |
| udp | 7,716 | 8,114 | 0.9510× | 0.95× | ✅ |
| connect | 18,303 | 20,601 | 0.8884× | 0.89× | ✅ |
| https | 106,715 | 109,367 | 0.9758× | 0.98× | ✅ |
| wss | 101,921 | 105,233 | 0.9685× | 0.97× | ✅ |
| atomic | 51,079 | 51,709 | 0.9878× | 0.98× | ✅ |
| process-mode | 15,865 | 17,835 | 0.8896× | 0.89× | ✅ |
| http2-concurrent | 358,682 | 422,454 | 0.8490× | 0.85× | ✅ |
| websocket-64k | 90,241 | 160,003 | 0.5640× | 0.57× | ✅ |
| websocket-fragmented | 12,167 | 17,413 | 0.6988× | 0.7× | ✅ |
| upload | 417,157 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,201 | 64,761 | 0.5127× | 0.52× | ✅ |
| client | 18,942 | 20,469 | 0.9254× | 0.93× | ✅ |
| socket | 20,152 | 21,775 | 0.9254× | 0.93× | ✅ |
| pgsql | 23,242 | 25,377 | 0.9159× | 0.92× | ✅ |
| sqlite | 23,829 | 25,929 | 0.9190× | 0.92× | ✅ |
| curl | 84,365 | 87,754 | 0.9614× | 0.97× | ✅ |
| dns | 230,724 | 234,830 | 0.9825× | 0.99× | ✅ |
| file | 110,302 | 140,059 | 0.7875× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
