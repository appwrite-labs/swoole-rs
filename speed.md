# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.9× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.94× | ✅ |
| service-health | 16,349 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,801 | 8,490 | 0.8010× | 0.81× | ✅ |
| timer | 184,127 | 274,510 | 0.6707× | 0.68× | ✅ |
| app | 128,598 | 139,520 | 0.9217× | 0.92× | ✅ |
| http2 | 19,078 | 21,458 | 0.8891× | 0.89× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,347 | 0.9894× | 0.98× | ✅ |
| mysql | 50,578 | 51,590 | 0.9804× | 0.97× | ✅ |
| http-client | 34,437 | 37,476 | 0.9189× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,059 | 0.9701× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9837× | 0.98× | ✅ |
| process-mode | 15,779 | 16,798 | 0.9393× | 0.94× | ✅ |
| http2-concurrent | 359,080 | 426,768 | 0.8414× | 0.85× | ✅ |
| websocket-64k | 84,754 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,845 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,689 | 0.5186× | 0.52× | ✅ |
| client | 18,755 | 20,189 | 0.9290× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,109 | 26,642 | 0.8674× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.91× | ✅ |
| curl | 83,500 | 87,776 | 0.9513× | 0.96× | ✅ |
| dns | 229,357 | 234,525 | 0.9780× | 0.99× | ✅ |
| file | 103,593 | 129,511 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
