# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `341aeae` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,715 | 15,214 | 0.9015× | 0.91× | ✅ |
| echo-1k | 16,758 | 18,165 | 0.9225× | 0.92× | ✅ |
| json | 22,050 | 23,170 | 0.9517× | 0.95× | ✅ |
| service-health | 16,308 | 17,782 | 0.9171× | 0.92× | ✅ |
| websocket | 6,736 | 8,192 | 0.8222× | 0.81× | ✅ |
| timer | 202,154 | 313,781 | 0.6443× | 0.65× | ✅ |
| app | 127,560 | 135,950 | 0.9383× | 0.93× | ✅ |
| http2 | 19,173 | 20,497 | 0.9354× | 0.92× | ✅ |
| table | 194,281 | 201,885 | 0.9623× | 0.96× | ✅ |
| channel | 137,023 | 155,726 | 0.8799× | 0.88× | ✅ |
| task | 32,076 | 33,272 | 0.9640× | 0.96× | ✅ |
| mysql | 50,290 | 51,085 | 0.9844× | 0.97× | ✅ |
| http-client | 33,664 | 35,782 | 0.9408× | 0.93× | ✅ |
| gzip | 194,278 | 197,095 | 0.9857× | 0.99× | ✅ |
| websocket-deflate | 180,021 | 181,562 | 0.9915× | 0.99× | ✅ |
| tcp-length | 4,662 | 4,766 | 0.9781× | 0.96× | ✅ |
| tcp-eof | 5,067 | 10,231 | 0.4952× | 0.5× | ✅ |
| udp | 7,616 | 7,987 | 0.9536× | 0.95× | ✅ |
| connect | 17,491 | 18,734 | 0.9336× | 0.93× | ✅ |
| https | 106,284 | 108,802 | 0.9769× | 0.98× | ✅ |
| wss | 101,574 | 104,797 | 0.9692× | 0.97× | ✅ |
| atomic | 50,423 | 51,276 | 0.9834× | 0.97× | ✅ |
| process-mode | 15,404 | 17,021 | 0.9050× | 0.89× | ✅ |
| http2-concurrent | 366,714 | 408,861 | 0.8969× | 0.89× | ✅ |
| websocket-64k | 90,037 | 159,692 | 0.5638× | 0.57× | ✅ |
| websocket-fragmented | 11,962 | 16,368 | 0.7308× | 0.72× | ✅ |
| upload | 418,897 | 1,322,429 | 0.3168× | 0.32× | ✅ |
| static | 25,364 | 41,028 | 0.6182× | 0.62× | ✅ |
| client | 18,596 | 19,720 | 0.9430× | 0.93× | ✅ |
| socket | 19,835 | 21,033 | 0.9431× | 0.93× | ✅ |
| pgsql | 22,888 | 24,662 | 0.9281× | 0.92× | ✅ |
| sqlite | 23,474 | 25,268 | 0.9290× | 0.93× | ✅ |
| curl | 86,069 | 90,550 | 0.9505× | 0.95× | ✅ |
| dns | 230,044 | 232,941 | 0.9876× | 0.99× | ✅ |
| file | 108,880 | 131,300 | 0.8292× | 0.83× | ✅ |

Geometric mean 0.8535×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
