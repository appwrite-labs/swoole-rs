# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `c51bfb0` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,981 | 15,796 | 0.8851× | 0.89× | ✅ |
| echo-1k | 17,035 | 18,762 | 0.9080× | 0.91× | ✅ |
| json | 22,298 | 23,703 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,353 | 0.9033× | 0.91× | ✅ |
| websocket | 6,926 | 8,495 | 0.8153× | 0.81× | ✅ |
| timer | 205,908 | 328,328 | 0.6271× | 0.63× | ✅ |
| app | 130,566 | 141,642 | 0.9218× | 0.92× | ✅ |
| http2 | 19,966 | 21,366 | 0.9345× | 0.92× | ✅ |
| table | 222,597 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,174 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,073 | 33,570 | 0.9852× | 0.98× | ✅ |
| mysql | 50,831 | 52,382 | 0.9704× | 0.97× | ✅ |
| http-client | 35,519 | 37,709 | 0.9419× | 0.93× | ✅ |
| gzip | 194,538 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,121 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,743 | 8,137 | 0.9516× | 0.95× | ✅ |
| connect | 18,369 | 20,597 | 0.8918× | 0.89× | ✅ |
| https | 106,799 | 109,367 | 0.9765× | 0.98× | ✅ |
| wss | 102,004 | 105,239 | 0.9693× | 0.97× | ✅ |
| atomic | 51,092 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,947 | 17,832 | 0.8942× | 0.89× | ✅ |
| http2-concurrent | 363,692 | 422,451 | 0.8609× | 0.85× | ✅ |
| websocket-64k | 90,269 | 159,999 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,338 | 17,413 | 0.6511× | 0.65× | ✅ |
| upload | 417,232 | 1,260,751 | 0.3309× | 0.34× | ✅ |
| static | 33,434 | 64,892 | 0.5152× | 0.52× | ✅ |
| client | 18,958 | 20,469 | 0.9262× | 0.93× | ✅ |
| socket | 20,167 | 21,775 | 0.9262× | 0.93× | ✅ |
| pgsql | 23,271 | 25,379 | 0.9170× | 0.92× | ✅ |
| sqlite | 23,861 | 25,929 | 0.9203× | 0.92× | ✅ |
| curl | 84,386 | 88,012 | 0.9588× | 0.96× | ✅ |
| dns | 231,024 | 234,852 | 0.9837× | 0.99× | ✅ |
| file | 110,561 | 139,970 | 0.7899× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
