# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d8e5bb8` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,744 | 0.8863× | 0.89× | ✅ |
| echo-1k | 17,012 | 18,711 | 0.9092× | 0.91× | ✅ |
| json | 22,279 | 23,652 | 0.9420× | 0.95× | ✅ |
| service-health | 16,581 | 18,353 | 0.9035× | 0.91× | ✅ |
| websocket | 6,903 | 8,472 | 0.8148× | 0.81× | ✅ |
| timer | 205,915 | 328,256 | 0.6273× | 0.63× | ✅ |
| app | 130,604 | 141,711 | 0.9216× | 0.92× | ✅ |
| http2 | 19,967 | 21,365 | 0.9346× | 0.92× | ✅ |
| table | 223,109 | 247,602 | 0.9011× | 0.91× | ✅ |
| channel | 92,174 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,073 | 33,571 | 0.9852× | 0.98× | ✅ |
| mysql | 50,789 | 52,381 | 0.9696× | 0.97× | ✅ |
| http-client | 35,519 | 37,709 | 0.9419× | 0.93× | ✅ |
| gzip | 194,538 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,124 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,744 | 8,136 | 0.9518× | 0.95× | ✅ |
| connect | 18,366 | 20,601 | 0.8915× | 0.89× | ✅ |
| https | 106,790 | 109,367 | 0.9764× | 0.98× | ✅ |
| wss | 102,009 | 105,243 | 0.9693× | 0.97× | ✅ |
| atomic | 51,095 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,949 | 17,839 | 0.8941× | 0.89× | ✅ |
| http2-concurrent | 363,697 | 422,451 | 0.8609× | 0.85× | ✅ |
| websocket-64k | 90,267 | 159,999 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,338 | 17,413 | 0.6511× | 0.65× | ✅ |
| upload | 417,221 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,405 | 64,863 | 0.5150× | 0.52× | ✅ |
| client | 18,958 | 20,469 | 0.9262× | 0.93× | ✅ |
| socket | 20,164 | 21,775 | 0.9260× | 0.93× | ✅ |
| pgsql | 23,274 | 25,376 | 0.9172× | 0.92× | ✅ |
| sqlite | 23,861 | 25,929 | 0.9203× | 0.92× | ✅ |
| curl | 84,390 | 87,834 | 0.9608× | 0.96× | ✅ |
| dns | 231,216 | 234,461 | 0.9862× | 0.99× | ✅ |
| file | 110,561 | 139,970 | 0.7899× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
