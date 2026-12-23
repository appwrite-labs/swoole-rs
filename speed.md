# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,976 | 23,610 | 0.9308× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.82× | ✅ |
| timer | 184,204 | 274,528 | 0.6710× | 0.75× | ✅ |
| app | 128,566 | 139,553 | 0.9213× | 0.92× | ✅ |
| http2 | 19,084 | 21,463 | 0.8892× | 0.9× | ✅ |
| table | 221,516 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,346 | 0.9894× | 0.98× | ✅ |
| mysql | 50,582 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,423 | 37,452 | 0.9191× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,410 | 0.4785× | 0.5× | ✅ |
| udp | 7,496 | 8,163 | 0.9183× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,565 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,804 | 0.9390× | 0.94295× | ✅ |
| http2-concurrent | 358,965 | 426,763 | 0.8411× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,951 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,768 | 0.6470× | 0.67× | ✅ |
| upload | 416,844 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,698 | 0.5185× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,497 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,109 | 26,651 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,603 | 87,795 | 0.9523× | 0.96× | ✅ |
| dns | 229,230 | 233,589 | 0.9813× | 0.99× | ✅ |
| file | 103,600 | 129,532 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
