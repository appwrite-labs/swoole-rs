# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.91× | ✅ |
| json | 21,980 | 23,618 | 0.9306× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.82× | ✅ |
| timer | 184,112 | 274,516 | 0.6707× | 0.75× | ✅ |
| app | 128,590 | 139,544 | 0.9215× | 0.92× | ✅ |
| http2 | 19,079 | 21,460 | 0.8891× | 0.9× | ✅ |
| table | 221,008 | 245,934 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,998 | 33,360 | 0.9892× | 0.98× | ✅ |
| mysql | 50,578 | 51,608 | 0.9800× | 0.97× | ✅ |
| http-client | 34,443 | 37,448 | 0.9197× | 0.93× | ✅ |
| gzip | 194,006 | 197,580 | 0.9819× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,410 | 0.4785× | 0.5× | ✅ |
| udp | 7,495 | 8,163 | 0.9182× | 0.95× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,084 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,793 | 0.9394× | 0.94295× | ✅ |
| http2-concurrent | 358,771 | 426,571 | 0.8411× | 0.85× | ✅ |
| websocket-64k | 84,756 | 159,951 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,768 | 0.6470× | 0.67× | ✅ |
| upload | 416,844 | 1,260,389 | 0.3307× | 0.34× | ✅ |
| static | 33,575 | 64,727 | 0.5187× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,965 | 21,497 | 0.9288× | 0.93× | ✅ |
| pgsql | 23,095 | 26,651 | 0.8666× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,674 | 87,717 | 0.9539× | 0.96× | ✅ |
| dns | 229,379 | 233,803 | 0.9811× | 0.99× | ✅ |
| file | 103,604 | 129,526 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
