# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `321fb6c` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,018 | 15,796 | 0.8875× | 0.89× | ✅ |
| echo-1k | 17,080 | 18,762 | 0.9103× | 0.91× | ✅ |
| json | 22,342 | 23,703 | 0.9426× | 0.95× | ✅ |
| service-health | 16,625 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,001 | 8,495 | 0.8241× | 0.81× | ✅ |
| timer | 206,079 | 328,401 | 0.6275× | 0.63× | ✅ |
| app | 130,575 | 141,676 | 0.9216× | 0.92× | ✅ |
| http2 | 19,969 | 21,366 | 0.9346× | 0.92× | ✅ |
| table | 224,181 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,222 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,131 | 33,567 | 0.9870× | 0.98× | ✅ |
| mysql | 50,915 | 52,385 | 0.9719× | 0.97× | ✅ |
| http-client | 35,581 | 37,707 | 0.9436× | 0.93× | ✅ |
| gzip | 194,577 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,115 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,945 | 0.9738× | 0.96× | ✅ |
| tcp-eof | 5,287 | 10,388 | 0.5090× | 0.5× | ✅ |
| udp | 7,740 | 8,137 | 0.9512× | 0.95× | ✅ |
| connect | 18,659 | 20,601 | 0.9058× | 0.89× | ✅ |
| https | 106,890 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,108 | 105,243 | 0.9702× | 0.97× | ✅ |
| atomic | 51,143 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,037 | 17,835 | 0.8992× | 0.89× | ✅ |
| http2-concurrent | 360,917 | 422,449 | 0.8543× | 0.85× | ✅ |
| websocket-64k | 90,332 | 160,003 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,421 | 17,410 | 0.6560× | 0.65× | ✅ |
| upload | 417,640 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,458 | 64,892 | 0.5156× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,243 | 21,776 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,312 | 25,377 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,889 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,280 | 88,012 | 0.9576× | 0.96× | ✅ |
| dns | 231,005 | 234,760 | 0.9840× | 0.99× | ✅ |
| file | 110,129 | 140,059 | 0.7863× | 0.79× | ✅ |

Geometric mean 0.8412×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
