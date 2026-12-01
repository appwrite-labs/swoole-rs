# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d8e5bb8` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,982 | 15,795 | 0.8852× | 0.89× | ✅ |
| echo-1k | 17,039 | 18,762 | 0.9081× | 0.91× | ✅ |
| json | 22,302 | 23,703 | 0.9409× | 0.95× | ✅ |
| service-health | 16,581 | 18,353 | 0.9035× | 0.91× | ✅ |
| websocket | 6,926 | 8,502 | 0.8147× | 0.81× | ✅ |
| timer | 205,976 | 328,613 | 0.6268× | 0.63× | ✅ |
| app | 130,580 | 141,702 | 0.9215× | 0.92× | ✅ |
| http2 | 19,978 | 21,368 | 0.9349× | 0.92× | ✅ |
| table | 222,597 | 247,158 | 0.9006× | 0.91× | ✅ |
| channel | 92,178 | 101,630 | 0.9070× | 0.9× | ✅ |
| task | 33,077 | 33,567 | 0.9854× | 0.98× | ✅ |
| mysql | 50,831 | 52,381 | 0.9704× | 0.97× | ✅ |
| http-client | 35,522 | 37,713 | 0.9419× | 0.93× | ✅ |
| gzip | 194,542 | 197,665 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,124 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9517× | 0.95× | ✅ |
| connect | 18,369 | 20,597 | 0.8918× | 0.89× | ✅ |
| https | 106,794 | 109,370 | 0.9764× | 0.98× | ✅ |
| wss | 102,005 | 105,239 | 0.9693× | 0.97× | ✅ |
| atomic | 51,092 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,950 | 17,839 | 0.8941× | 0.89× | ✅ |
| http2-concurrent | 363,722 | 422,451 | 0.8610× | 0.85× | ✅ |
| websocket-64k | 90,268 | 160,004 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,342 | 17,413 | 0.6513× | 0.65× | ✅ |
| upload | 417,236 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,369 | 64,827 | 0.5147× | 0.52× | ✅ |
| client | 18,955 | 20,469 | 0.9260× | 0.93× | ✅ |
| socket | 20,167 | 21,776 | 0.9261× | 0.93× | ✅ |
| pgsql | 23,271 | 25,375 | 0.9171× | 0.92× | ✅ |
| sqlite | 23,861 | 25,929 | 0.9203× | 0.92× | ✅ |
| curl | 84,391 | 87,979 | 0.9592× | 0.96× | ✅ |
| dns | 231,206 | 235,006 | 0.9838× | 0.99× | ✅ |
| file | 110,561 | 140,055 | 0.7894× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
