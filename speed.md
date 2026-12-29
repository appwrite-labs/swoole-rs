# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,976 | 23,610 | 0.9308× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,489 | 0.8011× | 0.81× | ✅ |
| timer | 184,189 | 274,548 | 0.6709× | 0.68× | ✅ |
| app | 128,576 | 139,537 | 0.9214× | 0.92× | ✅ |
| http2 | 19,078 | 21,457 | 0.8891× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,572 | 51,617 | 0.9798× | 0.97× | ✅ |
| http-client | 34,431 | 37,480 | 0.9186× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,507 | 0.9905× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9193× | 0.92× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,083 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,779 | 16,799 | 0.9393× | 0.94× | ✅ |
| http2-concurrent | 359,012 | 426,767 | 0.8412× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,853 | 16,771 | 0.6471× | 0.65× | ✅ |
| upload | 416,850 | 1,260,395 | 0.3307× | 0.34× | ✅ |
| static | 33,539 | 64,682 | 0.5185× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,499 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,111 | 26,642 | 0.8675× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.91× | ✅ |
| curl | 83,716 | 87,778 | 0.9537× | 0.96× | ✅ |
| dns | 229,281 | 233,673 | 0.9812× | 0.99× | ✅ |
| file | 103,592 | 129,511 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
