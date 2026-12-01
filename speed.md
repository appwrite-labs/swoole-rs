# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `2d48b86` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,982 | 15,796 | 0.8851× | 0.89× | ✅ |
| echo-1k | 17,035 | 18,762 | 0.9080× | 0.91× | ✅ |
| json | 22,299 | 23,703 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,353 | 0.9033× | 0.91× | ✅ |
| websocket | 6,926 | 8,498 | 0.8150× | 0.81× | ✅ |
| timer | 205,931 | 328,318 | 0.6272× | 0.63× | ✅ |
| app | 130,551 | 141,696 | 0.9213× | 0.92× | ✅ |
| http2 | 19,975 | 21,365 | 0.9349× | 0.92× | ✅ |
| table | 222,597 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,174 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,076 | 33,567 | 0.9854× | 0.98× | ✅ |
| mysql | 50,831 | 52,382 | 0.9704× | 0.97× | ✅ |
| http-client | 35,523 | 37,703 | 0.9422× | 0.93× | ✅ |
| gzip | 194,538 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,124 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9517× | 0.95× | ✅ |
| connect | 18,369 | 20,601 | 0.8917× | 0.89× | ✅ |
| https | 106,790 | 109,367 | 0.9764× | 0.98× | ✅ |
| wss | 102,007 | 105,243 | 0.9693× | 0.97× | ✅ |
| atomic | 51,095 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,947 | 17,831 | 0.8943× | 0.89× | ✅ |
| http2-concurrent | 363,726 | 422,455 | 0.8610× | 0.85× | ✅ |
| websocket-64k | 90,270 | 159,999 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,338 | 17,413 | 0.6511× | 0.65× | ✅ |
| upload | 417,232 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,433 | 64,892 | 0.5152× | 0.52× | ✅ |
| client | 18,958 | 20,466 | 0.9263× | 0.93× | ✅ |
| socket | 20,167 | 21,775 | 0.9262× | 0.93× | ✅ |
| pgsql | 23,270 | 25,378 | 0.9169× | 0.92× | ✅ |
| sqlite | 23,861 | 25,929 | 0.9203× | 0.92× | ✅ |
| curl | 84,391 | 88,011 | 0.9589× | 0.96× | ✅ |
| dns | 231,399 | 234,863 | 0.9853× | 0.99× | ✅ |
| file | 110,558 | 140,060 | 0.7894× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
