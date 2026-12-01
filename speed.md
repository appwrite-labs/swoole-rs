# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d8e5bb8` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,982 | 15,796 | 0.8851× | 0.89× | ✅ |
| echo-1k | 17,035 | 18,762 | 0.9079× | 0.91× | ✅ |
| json | 22,298 | 23,703 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,353 | 0.9033× | 0.91× | ✅ |
| websocket | 6,926 | 8,498 | 0.8150× | 0.81× | ✅ |
| timer | 205,864 | 328,355 | 0.6270× | 0.63× | ✅ |
| app | 130,580 | 141,692 | 0.9216× | 0.92× | ✅ |
| http2 | 19,971 | 21,365 | 0.9347× | 0.92× | ✅ |
| table | 222,597 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,174 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,073 | 33,571 | 0.9852× | 0.98× | ✅ |
| mysql | 50,831 | 52,385 | 0.9703× | 0.97× | ✅ |
| http-client | 35,519 | 37,707 | 0.9420× | 0.93× | ✅ |
| gzip | 194,542 | 197,665 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,124 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,385 | 0.5094× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9517× | 0.95× | ✅ |
| connect | 18,369 | 20,601 | 0.8917× | 0.89× | ✅ |
| https | 106,785 | 109,359 | 0.9765× | 0.98× | ✅ |
| wss | 102,007 | 105,239 | 0.9693× | 0.97× | ✅ |
| atomic | 51,092 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,947 | 17,842 | 0.8938× | 0.89× | ✅ |
| http2-concurrent | 363,847 | 422,454 | 0.8613× | 0.85× | ✅ |
| websocket-64k | 90,264 | 159,999 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,338 | 17,410 | 0.6513× | 0.65× | ✅ |
| upload | 417,232 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,456 | 64,914 | 0.5154× | 0.52× | ✅ |
| client | 18,958 | 20,469 | 0.9262× | 0.93× | ✅ |
| socket | 20,167 | 21,775 | 0.9262× | 0.93× | ✅ |
| pgsql | 23,272 | 25,379 | 0.9170× | 0.92× | ✅ |
| sqlite | 23,861 | 25,914 | 0.9208× | 0.92× | ✅ |
| curl | 84,386 | 87,978 | 0.9592× | 0.96× | ✅ |
| dns | 230,969 | 234,487 | 0.9850× | 0.99× | ✅ |
| file | 110,558 | 140,059 | 0.7894× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
