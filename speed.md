# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `341aeae` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,207 | 0.9021× | 0.91× | ✅ |
| echo-1k | 16,754 | 18,165 | 0.9223× | 0.92× | ✅ |
| json | 22,047 | 23,173 | 0.9514× | 0.95× | ✅ |
| service-health | 16,308 | 17,782 | 0.9171× | 0.92× | ✅ |
| websocket | 6,736 | 8,192 | 0.8223× | 0.81× | ✅ |
| timer | 202,229 | 313,994 | 0.6441× | 0.65× | ✅ |
| app | 127,550 | 135,991 | 0.9379× | 0.93× | ✅ |
| http2 | 19,182 | 20,502 | 0.9356× | 0.92× | ✅ |
| table | 194,790 | 201,885 | 0.9649× | 0.96× | ✅ |
| channel | 137,019 | 154,690 | 0.8858× | 0.88× | ✅ |
| task | 32,076 | 33,265 | 0.9642× | 0.96× | ✅ |
| mysql | 50,286 | 51,085 | 0.9844× | 0.97× | ✅ |
| http-client | 33,651 | 35,792 | 0.9402× | 0.93× | ✅ |
| gzip | 194,282 | 197,099 | 0.9857× | 0.99× | ✅ |
| websocket-deflate | 180,025 | 181,565 | 0.9915× | 0.99× | ✅ |
| tcp-length | 4,662 | 4,766 | 0.9781× | 0.96× | ✅ |
| tcp-eof | 5,067 | 10,231 | 0.4952× | 0.5× | ✅ |
| udp | 7,616 | 7,987 | 0.9536× | 0.95× | ✅ |
| connect | 17,491 | 18,734 | 0.9336× | 0.93× | ✅ |
| https | 106,284 | 108,809 | 0.9768× | 0.98× | ✅ |
| wss | 101,574 | 104,789 | 0.9693× | 0.97× | ✅ |
| atomic | 50,423 | 51,276 | 0.9834× | 0.97× | ✅ |
| process-mode | 15,407 | 17,024 | 0.9050× | 0.89× | ✅ |
| http2-concurrent | 366,668 | 408,893 | 0.8967× | 0.89× | ✅ |
| websocket-64k | 90,033 | 159,686 | 0.5638× | 0.57× | ✅ |
| websocket-fragmented | 11,966 | 16,360 | 0.7314× | 0.72× | ✅ |
| upload | 418,894 | 1,322,426 | 0.3168× | 0.32× | ✅ |
| static | 25,486 | 41,121 | 0.6198× | 0.62× | ✅ |
| client | 18,596 | 19,720 | 0.9430× | 0.93× | ✅ |
| socket | 19,832 | 21,026 | 0.9432× | 0.93× | ✅ |
| pgsql | 22,889 | 24,663 | 0.9281× | 0.92× | ✅ |
| sqlite | 23,478 | 25,268 | 0.9291× | 0.93× | ✅ |
| curl | 86,071 | 90,549 | 0.9505× | 0.95× | ✅ |
| dns | 230,142 | 233,011 | 0.9877× | 0.99× | ✅ |
| file | 108,735 | 131,151 | 0.8291× | 0.83× | ✅ |

Geometric mean 0.8538×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
