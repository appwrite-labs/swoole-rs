# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `4509d85` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.94× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,801 | 8,489 | 0.8011× | 0.81× | ✅ |
| timer | 184,164 | 274,565 | 0.6707× | 0.68× | ✅ |
| app | 128,608 | 139,526 | 0.9218× | 0.92× | ✅ |
| http2 | 19,084 | 21,461 | 0.8892× | 0.89× | ✅ |
| table | 221,516 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,578 | 51,617 | 0.9799× | 0.97× | ✅ |
| http-client | 34,433 | 37,476 | 0.9188× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,083 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,778 | 16,797 | 0.9393× | 0.94× | ✅ |
| http2-concurrent | 358,966 | 426,767 | 0.8411× | 0.85× | ✅ |
| websocket-64k | 84,761 | 159,960 | 0.5299× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,860 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9282× | 0.93× | ✅ |
| pgsql | 23,106 | 26,641 | 0.8673× | 0.87× | ✅ |
| sqlite | 23,509 | 25,848 | 0.9095× | 0.91× | ✅ |
| curl | 83,671 | 87,709 | 0.9540× | 0.96× | ✅ |
| dns | 229,504 | 233,695 | 0.9821× | 0.99× | ✅ |
| file | 103,586 | 129,507 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
