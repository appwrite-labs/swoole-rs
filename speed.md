# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `321fb6c` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,999 | 15,745 | 0.8891× | 0.89× | ✅ |
| echo-1k | 17,053 | 18,711 | 0.9114× | 0.91× | ✅ |
| json | 22,316 | 23,652 | 0.9435× | 0.95× | ✅ |
| service-health | 16,618 | 18,353 | 0.9055× | 0.91× | ✅ |
| websocket | 6,974 | 8,479 | 0.8226× | 0.81× | ✅ |
| timer | 206,048 | 328,285 | 0.6276× | 0.63× | ✅ |
| app | 130,584 | 141,427 | 0.9233× | 0.92× | ✅ |
| http2 | 19,974 | 21,365 | 0.9349× | 0.92× | ✅ |
| table | 224,110 | 247,602 | 0.9051× | 0.91× | ✅ |
| channel | 92,219 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,128 | 33,574 | 0.9867× | 0.98× | ✅ |
| mysql | 50,915 | 52,385 | 0.9719× | 0.97× | ✅ |
| http-client | 35,580 | 37,705 | 0.9436× | 0.93× | ✅ |
| gzip | 194,580 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,118 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,945 | 0.9738× | 0.96× | ✅ |
| tcp-eof | 5,287 | 10,385 | 0.5091× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9512× | 0.95× | ✅ |
| connect | 18,622 | 20,536 | 0.9068× | 0.89× | ✅ |
| https | 106,867 | 109,316 | 0.9776× | 0.98× | ✅ |
| wss | 102,086 | 105,210 | 0.9703× | 0.97× | ✅ |
| atomic | 51,136 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,017 | 17,777 | 0.9010× | 0.89× | ✅ |
| http2-concurrent | 359,025 | 419,409 | 0.8560× | 0.85× | ✅ |
| websocket-64k | 90,290 | 159,943 | 0.5645× | 0.57× | ✅ |
| websocket-fragmented | 11,371 | 17,331 | 0.6561× | 0.65× | ✅ |
| upload | 417,603 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,444 | 64,878 | 0.5155× | 0.52× | ✅ |
| client | 19,022 | 20,469 | 0.9293× | 0.93× | ✅ |
| socket | 20,235 | 21,775 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,313 | 25,379 | 0.9186× | 0.92× | ✅ |
| sqlite | 23,886 | 25,929 | 0.9212× | 0.92× | ✅ |
| curl | 84,283 | 87,831 | 0.9596× | 0.96× | ✅ |
| dns | 231,643 | 234,732 | 0.9868× | 0.99× | ✅ |
| file | 110,123 | 140,059 | 0.7863× | 0.79× | ✅ |

Geometric mean 0.8415×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
