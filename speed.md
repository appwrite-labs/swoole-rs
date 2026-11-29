# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `341aeae` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,715 | 15,221 | 0.9011× | 0.91× | ✅ |
| echo-1k | 16,758 | 18,165 | 0.9225× | 0.92× | ✅ |
| json | 22,050 | 23,161 | 0.9520× | 0.95× | ✅ |
| service-health | 16,308 | 17,771 | 0.9177× | 0.92× | ✅ |
| websocket | 6,740 | 8,189 | 0.8231× | 0.81× | ✅ |
| timer | 202,142 | 313,815 | 0.6441× | 0.65× | ✅ |
| app | 127,632 | 135,940 | 0.9389× | 0.93× | ✅ |
| http2 | 19,176 | 20,501 | 0.9354× | 0.92× | ✅ |
| table | 194,281 | 201,895 | 0.9623× | 0.96× | ✅ |
| channel | 137,038 | 154,716 | 0.8857× | 0.88× | ✅ |
| task | 32,091 | 33,319 | 0.9631× | 0.96× | ✅ |
| mysql | 50,289 | 51,088 | 0.9843× | 0.97× | ✅ |
| http-client | 33,653 | 35,813 | 0.9397× | 0.93× | ✅ |
| gzip | 194,288 | 197,100 | 0.9857× | 0.99× | ✅ |
| websocket-deflate | 179,984 | 181,570 | 0.9913× | 0.99× | ✅ |
| tcp-length | 4,662 | 4,764 | 0.9786× | 0.96× | ✅ |
| tcp-eof | 5,067 | 10,228 | 0.4954× | 0.5× | ✅ |
| udp | 7,616 | 7,987 | 0.9536× | 0.95× | ✅ |
| connect | 17,491 | 18,745 | 0.9331× | 0.93× | ✅ |
| https | 106,284 | 108,809 | 0.9768× | 0.98× | ✅ |
| wss | 101,572 | 104,805 | 0.9692× | 0.97× | ✅ |
| atomic | 50,420 | 51,304 | 0.9828× | 0.97× | ✅ |
| process-mode | 15,404 | 17,024 | 0.9048× | 0.89× | ✅ |
| http2-concurrent | 368,335 | 409,688 | 0.8991× | 0.89× | ✅ |
| websocket-64k | 90,036 | 159,700 | 0.5638× | 0.57× | ✅ |
| websocket-fragmented | 11,961 | 16,380 | 0.7302× | 0.72× | ✅ |
| upload | 418,900 | 1,322,435 | 0.3168× | 0.32× | ✅ |
| static | 25,428 | 41,069 | 0.6192× | 0.62× | ✅ |
| client | 18,596 | 19,730 | 0.9425× | 0.93× | ✅ |
| socket | 19,835 | 21,035 | 0.9430× | 0.93× | ✅ |
| pgsql | 22,885 | 24,663 | 0.9279× | 0.92× | ✅ |
| sqlite | 23,478 | 25,249 | 0.9298× | 0.93× | ✅ |
| curl | 86,065 | 90,417 | 0.9519× | 0.95× | ✅ |
| dns | 230,075 | 232,767 | 0.9884× | 0.99× | ✅ |
| file | 108,885 | 131,296 | 0.8293× | 0.83× | ✅ |

Geometric mean 0.8538×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
