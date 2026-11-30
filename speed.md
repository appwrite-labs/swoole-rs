# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `da9260a` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,714 | 15,214 | 0.9014× | 0.91× | ✅ |
| echo-1k | 16,758 | 18,162 | 0.9227× | 0.92× | ✅ |
| json | 22,051 | 23,161 | 0.9521× | 0.95× | ✅ |
| service-health | 16,308 | 17,777 | 0.9174× | 0.92× | ✅ |
| websocket | 6,740 | 8,189 | 0.8231× | 0.81× | ✅ |
| timer | 202,145 | 313,801 | 0.6442× | 0.65× | ✅ |
| app | 127,566 | 136,007 | 0.9379× | 0.93× | ✅ |
| http2 | 19,174 | 20,498 | 0.9354× | 0.92× | ✅ |
| table | 193,833 | 201,876 | 0.9602× | 0.96× | ✅ |
| channel | 137,023 | 154,678 | 0.8859× | 0.88× | ✅ |
| task | 32,073 | 33,268 | 0.9641× | 0.96× | ✅ |
| mysql | 50,294 | 51,085 | 0.9845× | 0.97× | ✅ |
| http-client | 33,650 | 35,797 | 0.9400× | 0.93× | ✅ |
| gzip | 194,290 | 197,095 | 0.9858× | 0.99× | ✅ |
| websocket-deflate | 180,021 | 181,562 | 0.9915× | 0.99× | ✅ |
| tcp-length | 4,662 | 4,763 | 0.9788× | 0.96× | ✅ |
| tcp-eof | 5,067 | 10,231 | 0.4952× | 0.5× | ✅ |
| udp | 7,616 | 7,986 | 0.9536× | 0.95× | ✅ |
| connect | 17,495 | 18,734 | 0.9338× | 0.93× | ✅ |
| https | 106,284 | 108,809 | 0.9768× | 0.98× | ✅ |
| wss | 101,573 | 104,796 | 0.9693× | 0.97× | ✅ |
| atomic | 50,423 | 51,285 | 0.9832× | 0.97× | ✅ |
| process-mode | 15,404 | 17,024 | 0.9048× | 0.89× | ✅ |
| http2-concurrent | 367,055 | 409,085 | 0.8973× | 0.89× | ✅ |
| websocket-64k | 90,035 | 159,684 | 0.5638× | 0.57× | ✅ |
| websocket-fragmented | 11,963 | 16,360 | 0.7312× | 0.72× | ✅ |
| upload | 418,892 | 1,322,430 | 0.3168× | 0.32× | ✅ |
| static | 25,457 | 41,092 | 0.6195× | 0.62× | ✅ |
| client | 18,598 | 19,730 | 0.9427× | 0.93× | ✅ |
| socket | 19,835 | 21,034 | 0.9430× | 0.93× | ✅ |
| pgsql | 22,888 | 24,663 | 0.9280× | 0.92× | ✅ |
| sqlite | 23,478 | 25,268 | 0.9291× | 0.93× | ✅ |
| curl | 86,067 | 90,418 | 0.9519× | 0.95× | ✅ |
| dns | 230,003 | 232,737 | 0.9883× | 0.99× | ✅ |
| file | 108,735 | 131,065 | 0.8296× | 0.83× | ✅ |

Geometric mean 0.8538×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
