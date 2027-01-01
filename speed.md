# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,976 | 23,618 | 0.9305× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,487 | 0.8013× | 0.81× | ✅ |
| timer | 184,153 | 274,498 | 0.6709× | 0.68× | ✅ |
| app | 128,581 | 139,551 | 0.9214× | 0.92× | ✅ |
| http2 | 19,077 | 21,461 | 0.8889× | 0.89× | ✅ |
| table | 221,008 | 245,934 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,611 | 0.9800× | 0.97× | ✅ |
| http-client | 34,437 | 37,476 | 0.9189× | 0.92× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,083 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,774 | 16,806 | 0.9386× | 0.94× | ✅ |
| http2-concurrent | 359,095 | 426,768 | 0.8414× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,964 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,775 | 0.6468× | 0.65× | ✅ |
| upload | 416,846 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,467 | 64,610 | 0.5180× | 0.52× | ✅ |
| client | 18,755 | 20,190 | 0.9289× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,111 | 26,631 | 0.8678× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.91× | ✅ |
| curl | 83,507 | 87,778 | 0.9513× | 0.96× | ✅ |
| dns | 228,936 | 234,104 | 0.9779× | 0.99× | ✅ |
| file | 103,584 | 129,511 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8323×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
