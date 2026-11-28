# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `341aeae` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,210 | 0.9019× | 0.91× | ✅ |
| echo-1k | 16,754 | 18,166 | 0.9223× | 0.92× | ✅ |
| json | 22,050 | 23,173 | 0.9515× | 0.95× | ✅ |
| service-health | 16,308 | 17,782 | 0.9171× | 0.92× | ✅ |
| websocket | 6,736 | 8,192 | 0.8222× | 0.81× | ✅ |
| timer | 202,173 | 314,005 | 0.6439× | 0.65× | ✅ |
| app | 127,544 | 135,933 | 0.9383× | 0.93× | ✅ |
| http2 | 19,173 | 20,495 | 0.9355× | 0.92× | ✅ |
| table | 194,281 | 201,885 | 0.9623× | 0.96× | ✅ |
| channel | 137,023 | 155,723 | 0.8799× | 0.88× | ✅ |
| task | 32,077 | 33,265 | 0.9643× | 0.96× | ✅ |
| mysql | 50,290 | 51,085 | 0.9844× | 0.97× | ✅ |
| http-client | 33,656 | 35,793 | 0.9403× | 0.93× | ✅ |
| gzip | 194,290 | 197,095 | 0.9858× | 0.99× | ✅ |
| websocket-deflate | 180,021 | 181,573 | 0.9915× | 0.99× | ✅ |
| tcp-length | 4,662 | 4,766 | 0.9781× | 0.96× | ✅ |
| tcp-eof | 5,067 | 10,231 | 0.4952× | 0.5× | ✅ |
| udp | 7,617 | 7,987 | 0.9537× | 0.95× | ✅ |
| connect | 17,494 | 18,734 | 0.9338× | 0.93× | ✅ |
| https | 106,284 | 108,809 | 0.9768× | 0.98× | ✅ |
| wss | 101,574 | 104,800 | 0.9692× | 0.97× | ✅ |
| atomic | 50,423 | 51,276 | 0.9834× | 0.97× | ✅ |
| process-mode | 15,404 | 17,024 | 0.9048× | 0.89× | ✅ |
| http2-concurrent | 366,714 | 408,861 | 0.8969× | 0.89× | ✅ |
| websocket-64k | 90,038 | 159,691 | 0.5638× | 0.57× | ✅ |
| websocket-fragmented | 11,962 | 16,372 | 0.7307× | 0.72× | ✅ |
| upload | 418,894 | 1,322,429 | 0.3168× | 0.32× | ✅ |
| static | 25,393 | 41,028 | 0.6189× | 0.62× | ✅ |
| client | 18,596 | 19,720 | 0.9430× | 0.93× | ✅ |
| socket | 19,835 | 21,036 | 0.9429× | 0.93× | ✅ |
| pgsql | 22,891 | 24,663 | 0.9282× | 0.92× | ✅ |
| sqlite | 23,478 | 25,268 | 0.9291× | 0.93× | ✅ |
| curl | 86,077 | 90,541 | 0.9507× | 0.95× | ✅ |
| dns | 230,023 | 232,424 | 0.9897× | 0.99× | ✅ |
| file | 108,880 | 131,300 | 0.8292× | 0.83× | ✅ |

Geometric mean 0.8536×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
