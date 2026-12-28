# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,980 | 23,615 | 0.9308× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,804 | 8,489 | 0.8015× | 0.81× | ✅ |
| timer | 184,208 | 274,536 | 0.6710× | 0.68× | ✅ |
| app | 128,594 | 139,500 | 0.9218× | 0.92× | ✅ |
| http2 | 19,077 | 21,457 | 0.8891× | 0.89× | ✅ |
| table | 221,004 | 245,931 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,359 | 0.9891× | 0.98× | ✅ |
| mysql | 50,578 | 51,605 | 0.9801× | 0.97× | ✅ |
| http-client | 34,437 | 37,455 | 0.9194× | 0.92× | ✅ |
| gzip | 194,367 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,801 | 0.9390× | 0.94× | ✅ |
| http2-concurrent | 359,117 | 426,768 | 0.8415× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,853 | 16,771 | 0.6471× | 0.65× | ✅ |
| upload | 416,864 | 1,260,396 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,498 | 0.9282× | 0.93× | ✅ |
| pgsql | 23,109 | 26,646 | 0.8673× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,613 | 87,784 | 0.9525× | 0.96× | ✅ |
| dns | 229,739 | 234,016 | 0.9817× | 0.99× | ✅ |
| file | 103,585 | 129,519 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
