# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,723 | 15,751 | 0.8712× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,800 | 8,485 | 0.8014× | 0.81× | ✅ |
| timer | 184,153 | 274,572 | 0.6707× | 0.68× | ✅ |
| app | 128,586 | 139,536 | 0.9215× | 0.92× | ✅ |
| http2 | 19,075 | 21,462 | 0.8888× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,175 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,582 | 51,604 | 0.9802× | 0.97× | ✅ |
| http-client | 34,442 | 37,462 | 0.9194× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,164 | 0.9191× | 0.92× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,566 | 109,075 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9837× | 0.98× | ✅ |
| process-mode | 15,779 | 16,805 | 0.9390× | 0.94× | ✅ |
| http2-concurrent | 358,875 | 426,763 | 0.8409× | 0.85× | ✅ |
| websocket-64k | 84,756 | 159,960 | 0.5299× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.65× | ✅ |
| upload | 416,846 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,514 | 64,657 | 0.5183× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,109 | 26,640 | 0.8674× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.91× | ✅ |
| curl | 83,515 | 87,639 | 0.9529× | 0.96× | ✅ |
| dns | 229,455 | 233,847 | 0.9812× | 0.99× | ✅ |
| file | 103,589 | 129,510 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
