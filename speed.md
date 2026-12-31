# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,723 | 15,747 | 0.8714× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.9× | ✅ |
| json | 21,980 | 23,610 | 0.9310× | 0.94× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,801 | 8,489 | 0.8011× | 0.81× | ✅ |
| timer | 184,117 | 274,526 | 0.6707× | 0.68× | ✅ |
| app | 128,617 | 139,587 | 0.9214× | 0.92× | ✅ |
| http2 | 19,076 | 21,461 | 0.8889× | 0.89× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,996 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,578 | 51,613 | 0.9799× | 0.97× | ✅ |
| http-client | 34,441 | 37,476 | 0.9190× | 0.92× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,779 | 16,793 | 0.9396× | 0.94× | ✅ |
| http2-concurrent | 358,939 | 426,571 | 0.8415× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,960 | 0.5299× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.65× | ✅ |
| upload | 416,850 | 1,260,392 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,111 | 26,652 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,755 | 87,711 | 0.9549× | 0.96× | ✅ |
| dns | 229,206 | 233,913 | 0.9799× | 0.99× | ✅ |
| file | 103,580 | 129,520 | 0.7997× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
