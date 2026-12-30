# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.9× | ✅ |
| json | 21,980 | 23,618 | 0.9306× | 0.94× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.89× | ✅ |
| websocket | 6,801 | 8,489 | 0.8011× | 0.81× | ✅ |
| timer | 184,128 | 274,512 | 0.6707× | 0.68× | ✅ |
| app | 128,606 | 139,576 | 0.9214× | 0.92× | ✅ |
| http2 | 19,078 | 21,458 | 0.8891× | 0.89× | ✅ |
| table | 221,008 | 245,934 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,350 | 0.9893× | 0.98× | ✅ |
| mysql | 50,582 | 51,596 | 0.9804× | 0.97× | ✅ |
| http-client | 34,436 | 37,477 | 0.9188× | 0.92× | ✅ |
| gzip | 194,006 | 197,580 | 0.9819× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9193× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,792 | 0.9395× | 0.94× | ✅ |
| http2-concurrent | 359,106 | 426,575 | 0.8418× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,853 | 16,771 | 0.6471× | 0.65× | ✅ |
| upload | 416,850 | 1,260,390 | 0.3307× | 0.34× | ✅ |
| static | 33,575 | 64,718 | 0.5188× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,502 | 0.9280× | 0.93× | ✅ |
| pgsql | 23,109 | 26,652 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,853 | 87,707 | 0.9561× | 0.96× | ✅ |
| dns | 229,293 | 233,850 | 0.9805× | 0.99× | ✅ |
| file | 103,585 | 129,523 | 0.7997× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
