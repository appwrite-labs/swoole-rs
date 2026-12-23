# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,976 | 23,618 | 0.9304× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.82× | ✅ |
| timer | 184,153 | 274,530 | 0.6708× | 0.75× | ✅ |
| app | 128,592 | 139,594 | 0.9212× | 0.92× | ✅ |
| http2 | 19,075 | 21,462 | 0.8888× | 0.9× | ✅ |
| table | 221,008 | 245,931 | 0.8987× | 0.91× | ✅ |
| channel | 92,175 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,350 | 0.9893× | 0.98× | ✅ |
| mysql | 50,580 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,438 | 37,479 | 0.9189× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9193× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,566 | 109,083 | 0.9769× | 0.98× | ✅ |
| wss | 101,914 | 105,049 | 0.9701× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9389× | 0.94295× | ✅ |
| http2-concurrent | 359,251 | 426,767 | 0.8418× | 0.85× | ✅ |
| websocket-64k | 84,756 | 159,959 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.67× | ✅ |
| upload | 416,847 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,109 | 26,651 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,668 | 87,787 | 0.9531× | 0.96× | ✅ |
| dns | 228,970 | 233,954 | 0.9787× | 0.99× | ✅ |
| file | 103,587 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8323×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
