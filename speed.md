# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `4509d85` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.81× | ✅ |
| timer | 184,149 | 274,523 | 0.6708× | 0.68× | ✅ |
| app | 128,600 | 139,530 | 0.9217× | 0.92× | ✅ |
| http2 | 19,083 | 21,462 | 0.8891× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,356 | 0.9891× | 0.98× | ✅ |
| mysql | 50,582 | 51,604 | 0.9802× | 0.97× | ✅ |
| http-client | 34,437 | 37,462 | 0.9193× | 0.92× | ✅ |
| gzip | 194,011 | 197,583 | 0.9819× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,570 | 109,075 | 0.9770× | 0.98× | ✅ |
| wss | 101,921 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,806 | 0.9390× | 0.94× | ✅ |
| http2-concurrent | 359,066 | 426,768 | 0.8414× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,853 | 16,771 | 0.6471× | 0.65× | ✅ |
| upload | 416,850 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,689 | 0.5186× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,110 | 26,652 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,600 | 87,711 | 0.9531× | 0.96× | ✅ |
| dns | 229,193 | 234,172 | 0.9787× | 0.99× | ✅ |
| file | 103,588 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
