# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,980 | 23,606 | 0.9311× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,804 | 8,489 | 0.8015× | 0.81× | ✅ |
| timer | 184,260 | 274,572 | 0.6711× | 0.68× | ✅ |
| app | 128,548 | 139,512 | 0.9214× | 0.92× | ✅ |
| http2 | 19,067 | 21,461 | 0.8884× | 0.89× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,175 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,350 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,617 | 0.9799× | 0.97× | ✅ |
| http-client | 34,431 | 37,473 | 0.9188× | 0.92× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,576 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,805 | 0.9388× | 0.94× | ✅ |
| http2-concurrent | 359,387 | 426,763 | 0.8421× | 0.85× | ✅ |
| websocket-64k | 84,757 | 159,960 | 0.5299× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,848 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,431 | 64,574 | 0.5177× | 0.52× | ✅ |
| client | 18,758 | 20,189 | 0.9291× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,110 | 26,644 | 0.8674× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9096× | 0.91× | ✅ |
| curl | 83,911 | 87,778 | 0.9559× | 0.96× | ✅ |
| dns | 229,608 | 233,837 | 0.9819× | 0.99× | ✅ |
| file | 103,596 | 129,507 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
