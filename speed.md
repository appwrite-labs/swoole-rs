# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,723 | 15,751 | 0.8713× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.81× | ✅ |
| timer | 184,178 | 274,539 | 0.6709× | 0.68× | ✅ |
| app | 128,591 | 139,510 | 0.9217× | 0.92× | ✅ |
| http2 | 19,074 | 21,462 | 0.8888× | 0.89× | ✅ |
| table | 221,516 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,355 | 0.9893× | 0.98× | ✅ |
| mysql | 50,577 | 51,608 | 0.9800× | 0.97× | ✅ |
| http-client | 34,436 | 37,461 | 0.9192× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,801 | 0.9390× | 0.94× | ✅ |
| http2-concurrent | 359,122 | 426,767 | 0.8415× | 0.85× | ✅ |
| websocket-64k | 84,756 | 159,959 | 0.5299× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,845 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,502 | 0.9281× | 0.93× | ✅ |
| pgsql | 23,110 | 26,652 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,509 | 25,857 | 0.9092× | 0.91× | ✅ |
| curl | 83,847 | 87,707 | 0.9560× | 0.96× | ✅ |
| dns | 229,683 | 234,236 | 0.9806× | 0.99× | ✅ |
| file | 103,581 | 129,519 | 0.7997× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
