# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.82× | ✅ |
| timer | 184,174 | 274,529 | 0.6709× | 0.75× | ✅ |
| app | 128,608 | 139,491 | 0.9220× | 0.92× | ✅ |
| http2 | 19,074 | 21,463 | 0.8887× | 0.9× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,991 | 33,360 | 0.9890× | 0.98× | ✅ |
| mysql | 50,578 | 51,608 | 0.9800× | 0.97× | ✅ |
| http-client | 34,438 | 37,452 | 0.9195× | 0.93× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,410 | 0.4785× | 0.5× | ✅ |
| udp | 7,495 | 8,163 | 0.9182× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,560 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,779 | 16,799 | 0.9393× | 0.94295× | ✅ |
| http2-concurrent | 359,091 | 426,768 | 0.8414× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,955 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,853 | 16,768 | 0.6472× | 0.67× | ✅ |
| upload | 416,848 | 1,260,402 | 0.3307× | 0.34× | ✅ |
| static | 33,539 | 64,691 | 0.5184× | 0.52× | ✅ |
| client | 18,760 | 20,190 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,497 | 0.9285× | 0.93× | ✅ |
| pgsql | 23,112 | 26,643 | 0.8674× | 0.88× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.92× | ✅ |
| curl | 83,504 | 87,784 | 0.9512× | 0.96× | ✅ |
| dns | 229,385 | 234,065 | 0.9800× | 0.99× | ✅ |
| file | 103,606 | 129,520 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
