# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,800 | 8,490 | 0.8009× | 0.81× | ✅ |
| timer | 184,171 | 274,515 | 0.6709× | 0.68× | ✅ |
| app | 128,590 | 139,595 | 0.9212× | 0.92× | ✅ |
| http2 | 19,073 | 21,457 | 0.8889× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,573 | 51,617 | 0.9798× | 0.97× | ✅ |
| http-client | 34,438 | 37,469 | 0.9191× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,570 | 109,075 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,793 | 0.9394× | 0.94× | ✅ |
| http2-concurrent | 359,232 | 426,575 | 0.8421× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,959 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.65× | ✅ |
| upload | 416,847 | 1,260,390 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,642 | 0.5178× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,110 | 26,651 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,501 | 87,786 | 0.9512× | 0.96× | ✅ |
| dns | 229,228 | 234,126 | 0.9791× | 0.99× | ✅ |
| file | 103,602 | 129,515 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
