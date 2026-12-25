# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.91× | ✅ |
| json | 21,979 | 23,609 | 0.9310× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,490 | 0.8010× | 0.82× | ✅ |
| timer | 184,149 | 274,550 | 0.6707× | 0.75× | ✅ |
| app | 128,574 | 139,585 | 0.9211× | 0.92× | ✅ |
| http2 | 19,077 | 21,458 | 0.8891× | 0.9× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,998 | 33,346 | 0.9896× | 0.98× | ✅ |
| mysql | 50,578 | 51,611 | 0.9800× | 0.97× | ✅ |
| http-client | 34,442 | 37,470 | 0.9192× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.95× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,084 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,773 | 16,797 | 0.9391× | 0.94295× | ✅ |
| http2-concurrent | 358,893 | 426,576 | 0.8413× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.67× | ✅ |
| upload | 416,850 | 1,260,386 | 0.3307× | 0.34× | ✅ |
| static | 33,539 | 64,682 | 0.5185× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,499 | 0.9282× | 0.93× | ✅ |
| pgsql | 23,106 | 26,652 | 0.8670× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,507 | 87,773 | 0.9514× | 0.96× | ✅ |
| dns | 229,280 | 233,899 | 0.9803× | 0.99× | ✅ |
| file | 103,580 | 129,518 | 0.7997× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
