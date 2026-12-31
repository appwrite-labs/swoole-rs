# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,490 | 0.8010× | 0.81× | ✅ |
| timer | 184,159 | 274,549 | 0.6708× | 0.68× | ✅ |
| app | 128,592 | 139,569 | 0.9214× | 0.92× | ✅ |
| http2 | 19,079 | 21,457 | 0.8891× | 0.89× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,180 | 101,713 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,575 | 51,617 | 0.9798× | 0.97× | ✅ |
| http-client | 34,443 | 37,468 | 0.9193× | 0.92× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,566 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,774 | 16,801 | 0.9389× | 0.94× | ✅ |
| http2-concurrent | 359,056 | 426,768 | 0.8413× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,964 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,853 | 16,774 | 0.6470× | 0.65× | ✅ |
| upload | 416,864 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,689 | 0.5186× | 0.52× | ✅ |
| client | 18,755 | 20,190 | 0.9289× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,062 | 26,650 | 0.8654× | 0.87× | ✅ |
| sqlite | 23,509 | 25,857 | 0.9092× | 0.91× | ✅ |
| curl | 83,603 | 87,781 | 0.9524× | 0.96× | ✅ |
| dns | 228,802 | 233,812 | 0.9786× | 0.99× | ✅ |
| file | 103,591 | 129,519 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8323×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
