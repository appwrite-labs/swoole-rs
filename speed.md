# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.94× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.81× | ✅ |
| timer | 184,117 | 274,548 | 0.6706× | 0.68× | ✅ |
| app | 128,563 | 139,536 | 0.9214× | 0.92× | ✅ |
| http2 | 19,081 | 21,456 | 0.8893× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,617 | 0.9799× | 0.97× | ✅ |
| http-client | 34,436 | 37,476 | 0.9189× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,779 | 16,806 | 0.9389× | 0.94× | ✅ |
| http2-concurrent | 359,138 | 426,767 | 0.8415× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.65× | ✅ |
| upload | 416,850 | 1,260,395 | 0.3307× | 0.34× | ✅ |
| static | 33,463 | 64,606 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,499 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,105 | 26,651 | 0.8670× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,668 | 87,787 | 0.9531× | 0.96× | ✅ |
| dns | 229,426 | 234,043 | 0.9803× | 0.99× | ✅ |
| file | 103,583 | 129,519 | 0.7997× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
