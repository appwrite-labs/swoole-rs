# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.9× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,805 | 8,490 | 0.8015× | 0.81× | ✅ |
| timer | 184,139 | 274,651 | 0.6704× | 0.68× | ✅ |
| app | 128,594 | 139,552 | 0.9215× | 0.92× | ✅ |
| http2 | 19,078 | 21,458 | 0.8891× | 0.89× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,601 | 0.9802× | 0.97× | ✅ |
| http-client | 34,441 | 37,461 | 0.9194× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,566 | 109,083 | 0.9769× | 0.98× | ✅ |
| wss | 101,916 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9388× | 0.94× | ✅ |
| http2-concurrent | 359,382 | 426,768 | 0.8421× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,959 | 0.5299× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6467× | 0.65× | ✅ |
| upload | 416,845 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,438 | 64,581 | 0.5178× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,503 | 0.9280× | 0.93× | ✅ |
| pgsql | 23,111 | 26,642 | 0.8674× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.91× | ✅ |
| curl | 83,453 | 87,777 | 0.9507× | 0.96× | ✅ |
| dns | 229,466 | 233,667 | 0.9820× | 0.99× | ✅ |
| file | 103,592 | 129,509 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
