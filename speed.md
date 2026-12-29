# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.94× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,801 | 8,490 | 0.8010× | 0.81× | ✅ |
| timer | 184,119 | 274,505 | 0.6707× | 0.68× | ✅ |
| app | 128,588 | 139,559 | 0.9214× | 0.92× | ✅ |
| http2 | 19,067 | 21,456 | 0.8886× | 0.89× | ✅ |
| table | 221,516 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,175 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,582 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,433 | 37,472 | 0.9189× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,918 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,778 | 16,804 | 0.9389× | 0.94× | ✅ |
| http2-concurrent | 358,906 | 426,763 | 0.8410× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,959 | 0.5299× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.65× | ✅ |
| upload | 416,846 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,186 | 0.9294× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,110 | 26,652 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,509 | 25,859 | 0.9091× | 0.91× | ✅ |
| curl | 83,848 | 87,646 | 0.9567× | 0.96× | ✅ |
| dns | 229,236 | 233,673 | 0.9810× | 0.99× | ✅ |
| file | 103,585 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
