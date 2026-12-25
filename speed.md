# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,979 | 23,615 | 0.9307× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,804 | 8,490 | 0.8014× | 0.82× | ✅ |
| timer | 184,155 | 274,531 | 0.6708× | 0.75× | ✅ |
| app | 128,591 | 139,495 | 0.9218× | 0.92× | ✅ |
| http2 | 19,079 | 21,456 | 0.8892× | 0.9× | ✅ |
| table | 221,008 | 245,934 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,346 | 0.9896× | 0.98× | ✅ |
| mysql | 50,582 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,436 | 37,476 | 0.9189× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,850 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,806 | 0.9390× | 0.94295× | ✅ |
| http2-concurrent | 359,138 | 426,767 | 0.8415× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.67× | ✅ |
| upload | 416,850 | 1,260,395 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,761 | 20,189 | 0.9293× | 0.93× | ✅ |
| socket | 19,959 | 21,503 | 0.9282× | 0.93× | ✅ |
| pgsql | 23,110 | 26,652 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,509 | 25,857 | 0.9092× | 0.92× | ✅ |
| curl | 83,848 | 87,645 | 0.9567× | 0.96× | ✅ |
| dns | 229,473 | 234,311 | 0.9794× | 0.99× | ✅ |
| file | 103,589 | 129,519 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
