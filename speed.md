# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `256f8dc` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,018 | 15,796 | 0.8875× | 0.89× | ✅ |
| echo-1k | 17,076 | 18,762 | 0.9102× | 0.91× | ✅ |
| json | 22,343 | 23,703 | 0.9426× | 0.95× | ✅ |
| service-health | 16,625 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 6,997 | 8,495 | 0.8237× | 0.81× | ✅ |
| timer | 206,037 | 328,425 | 0.6273× | 0.63× | ✅ |
| app | 130,589 | 141,759 | 0.9212× | 0.92× | ✅ |
| http2 | 19,968 | 21,365 | 0.9346× | 0.92× | ✅ |
| table | 224,181 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,222 | 101,626 | 0.9075× | 0.9× | ✅ |
| task | 33,049 | 33,464 | 0.9876× | 0.98× | ✅ |
| mysql | 50,838 | 52,164 | 0.9746× | 0.97× | ✅ |
| http-client | 35,569 | 37,698 | 0.9435× | 0.93× | ✅ |
| gzip | 194,447 | 197,420 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,154 | 181,592 | 0.9921× | 0.99× | ✅ |
| tcp-length | 4,792 | 4,922 | 0.9737× | 0.96× | ✅ |
| tcp-eof | 5,264 | 10,365 | 0.5079× | 0.5× | ✅ |
| udp | 7,716 | 8,113 | 0.9511× | 0.95× | ✅ |
| connect | 18,659 | 20,601 | 0.9058× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,108 | 105,243 | 0.9702× | 0.97× | ✅ |
| atomic | 51,143 | 51,706 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,038 | 17,839 | 0.8990× | 0.89× | ✅ |
| http2-concurrent | 360,866 | 422,451 | 0.8542× | 0.85× | ✅ |
| websocket-64k | 90,333 | 159,999 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,418 | 17,413 | 0.6557× | 0.65× | ✅ |
| upload | 417,636 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,458 | 64,892 | 0.5156× | 0.52× | ✅ |
| client | 19,026 | 20,469 | 0.9295× | 0.93× | ✅ |
| socket | 20,242 | 21,776 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,314 | 25,376 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,889 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,282 | 88,012 | 0.9576× | 0.96× | ✅ |
| dns | 231,236 | 234,125 | 0.9877× | 0.99× | ✅ |
| file | 110,125 | 140,059 | 0.7863× | 0.79× | ✅ |

Geometric mean 0.8413×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
