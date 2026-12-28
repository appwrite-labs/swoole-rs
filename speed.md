# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,976 | 23,618 | 0.9305× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,487 | 0.8013× | 0.81× | ✅ |
| timer | 184,195 | 274,664 | 0.6706× | 0.68× | ✅ |
| app | 128,582 | 139,520 | 0.9216× | 0.92× | ✅ |
| http2 | 19,084 | 21,461 | 0.8892× | 0.89× | ✅ |
| table | 221,008 | 245,931 | 0.8987× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,614 | 0.9799× | 0.97× | ✅ |
| http-client | 34,436 | 37,473 | 0.9190× | 0.92× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,802 | 0.9392× | 0.94× | ✅ |
| http2-concurrent | 359,108 | 426,767 | 0.8415× | 0.85× | ✅ |
| websocket-64k | 84,754 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,854 | 16,774 | 0.6470× | 0.65× | ✅ |
| upload | 416,864 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,463 | 64,606 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,186 | 0.9293× | 0.93× | ✅ |
| socket | 19,955 | 21,502 | 0.9280× | 0.93× | ✅ |
| pgsql | 23,111 | 26,651 | 0.8672× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,542 | 87,788 | 0.9516× | 0.96× | ✅ |
| dns | 229,344 | 233,876 | 0.9806× | 0.99× | ✅ |
| file | 103,580 | 129,519 | 0.7997× | 0.79× | ✅ |

Geometric mean 0.8323×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
