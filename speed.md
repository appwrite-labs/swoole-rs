# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `321fb6c` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,022 | 15,792 | 0.8879× | 0.89× | ✅ |
| echo-1k | 17,080 | 18,762 | 0.9104× | 0.91× | ✅ |
| json | 22,342 | 23,703 | 0.9426× | 0.95× | ✅ |
| service-health | 16,629 | 18,349 | 0.9062× | 0.91× | ✅ |
| websocket | 7,001 | 8,499 | 0.8238× | 0.81× | ✅ |
| timer | 206,021 | 328,326 | 0.6275× | 0.63× | ✅ |
| app | 130,586 | 141,744 | 0.9213× | 0.92× | ✅ |
| http2 | 19,973 | 21,365 | 0.9348× | 0.92× | ✅ |
| table | 224,181 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,222 | 101,626 | 0.9075× | 0.9× | ✅ |
| task | 33,128 | 33,574 | 0.9867× | 0.98× | ✅ |
| mysql | 50,915 | 52,385 | 0.9719× | 0.97× | ✅ |
| http-client | 35,580 | 37,706 | 0.9436× | 0.93× | ✅ |
| gzip | 194,577 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,118 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,948 | 0.9732× | 0.96× | ✅ |
| tcp-eof | 5,287 | 10,388 | 0.5090× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9511× | 0.95× | ✅ |
| connect | 18,656 | 20,601 | 0.9056× | 0.89× | ✅ |
| https | 106,890 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,108 | 105,243 | 0.9702× | 0.97× | ✅ |
| atomic | 51,143 | 51,706 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,038 | 17,831 | 0.8995× | 0.89× | ✅ |
| http2-concurrent | 360,888 | 422,451 | 0.8543× | 0.85× | ✅ |
| websocket-64k | 90,332 | 160,003 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,418 | 17,414 | 0.6557× | 0.65× | ✅ |
| upload | 417,636 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,509 | 64,943 | 0.5160× | 0.52× | ✅ |
| client | 19,026 | 20,469 | 0.9295× | 0.93× | ✅ |
| socket | 20,243 | 21,776 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,313 | 25,378 | 0.9186× | 0.92× | ✅ |
| sqlite | 23,886 | 25,929 | 0.9212× | 0.92× | ✅ |
| curl | 84,283 | 87,832 | 0.9596× | 0.96× | ✅ |
| dns | 231,508 | 234,599 | 0.9868× | 0.99× | ✅ |
| file | 110,123 | 140,059 | 0.7863× | 0.79× | ✅ |

Geometric mean 0.8413×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
