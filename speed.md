# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,739 | 0.8717× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,705 | 0.8990× | 0.91× | ✅ |
| json | 21,980 | 23,604 | 0.9312× | 0.95× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.91× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.82× | ✅ |
| timer | 184,166 | 274,524 | 0.6709× | 0.75× | ✅ |
| app | 128,551 | 139,556 | 0.9211× | 0.92× | ✅ |
| http2 | 19,079 | 21,462 | 0.8889× | 0.9× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,705 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,363 | 0.9889× | 0.98× | ✅ |
| mysql | 50,578 | 51,605 | 0.9801× | 0.97× | ✅ |
| http-client | 34,429 | 37,478 | 0.9186× | 0.93× | ✅ |
| gzip | 194,367 | 197,575 | 0.9838× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.95× | ✅ |
| connect | 18,294 | 20,386 | 0.8974× | 0.89714× | ✅ |
| https | 106,570 | 109,083 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,805 | 0.9387× | 0.94295× | ✅ |
| http2-concurrent | 359,390 | 426,767 | 0.8421× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,959 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.67× | ✅ |
| upload | 416,861 | 1,260,388 | 0.3307× | 0.34× | ✅ |
| static | 33,568 | 64,673 | 0.5190× | 0.52× | ✅ |
| client | 18,760 | 20,190 | 0.9292× | 0.93× | ✅ |
| socket | 19,971 | 21,503 | 0.9288× | 0.93× | ✅ |
| pgsql | 23,185 | 26,652 | 0.8699× | 0.88× | ✅ |
| sqlite | 23,573 | 25,917 | 0.9096× | 0.92× | ✅ |
| curl | 83,498 | 87,767 | 0.9514× | 0.96× | ✅ |
| dns | 229,200 | 233,823 | 0.9802× | 0.99× | ✅ |
| file | 103,570 | 129,518 | 0.7997× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
