# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,980 | 23,606 | 0.9311× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,805 | 8,487 | 0.8019× | 0.81× | ✅ |
| timer | 184,144 | 274,513 | 0.6708× | 0.68× | ✅ |
| app | 128,610 | 139,521 | 0.9218× | 0.92× | ✅ |
| http2 | 19,079 | 21,457 | 0.8892× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,613 | 0.9799× | 0.97× | ✅ |
| http-client | 34,442 | 37,473 | 0.9191× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,164 | 0.9191× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,801 | 0.9392× | 0.94× | ✅ |
| http2-concurrent | 358,964 | 426,768 | 0.8411× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,964 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,859 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,467 | 64,610 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,503 | 0.9280× | 0.93× | ✅ |
| pgsql | 23,109 | 26,652 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,509 | 25,857 | 0.9092× | 0.91× | ✅ |
| curl | 83,778 | 87,783 | 0.9544× | 0.96× | ✅ |
| dns | 229,498 | 233,964 | 0.9809× | 0.99× | ✅ |
| file | 103,593 | 129,517 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
