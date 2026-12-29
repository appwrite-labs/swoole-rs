# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,980 | 23,610 | 0.9310× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.81× | ✅ |
| timer | 184,202 | 274,578 | 0.6709× | 0.68× | ✅ |
| app | 128,592 | 139,556 | 0.9214× | 0.92× | ✅ |
| http2 | 19,081 | 21,462 | 0.8891× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,346 | 0.9894× | 0.98× | ✅ |
| mysql | 50,578 | 51,613 | 0.9799× | 0.97× | ✅ |
| http-client | 34,441 | 37,472 | 0.9191× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,561 | 109,083 | 0.9769× | 0.98× | ✅ |
| wss | 101,921 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,774 | 16,798 | 0.9391× | 0.94× | ✅ |
| http2-concurrent | 359,321 | 426,768 | 0.8420× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6467× | 0.65× | ✅ |
| upload | 416,845 | 1,260,402 | 0.3307× | 0.34× | ✅ |
| static | 33,499 | 64,613 | 0.5185× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,961 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,106 | 26,652 | 0.8670× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,601 | 87,740 | 0.9528× | 0.96× | ✅ |
| dns | 229,396 | 234,006 | 0.9803× | 0.99× | ✅ |
| file | 103,588 | 129,522 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
