# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.9× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,801 | 8,489 | 0.8011× | 0.81× | ✅ |
| timer | 184,183 | 274,530 | 0.6709× | 0.68× | ✅ |
| app | 128,554 | 139,507 | 0.9215× | 0.92× | ✅ |
| http2 | 19,077 | 21,461 | 0.8889× | 0.89× | ✅ |
| table | 221,516 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,360 | 0.9890× | 0.98× | ✅ |
| mysql | 50,578 | 51,608 | 0.9800× | 0.97× | ✅ |
| http-client | 34,437 | 37,462 | 0.9192× | 0.92× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,566 | 109,075 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9389× | 0.94× | ✅ |
| http2-concurrent | 359,032 | 426,768 | 0.8413× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6467× | 0.65× | ✅ |
| upload | 416,860 | 1,260,400 | 0.3307× | 0.34× | ✅ |
| static | 33,438 | 64,581 | 0.5178× | 0.52× | ✅ |
| client | 18,755 | 20,189 | 0.9290× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,114 | 26,652 | 0.8672× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,842 | 87,707 | 0.9559× | 0.96× | ✅ |
| dns | 229,469 | 233,744 | 0.9817× | 0.99× | ✅ |
| file | 103,593 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
