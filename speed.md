# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.91× | ✅ |
| json | 21,979 | 23,609 | 0.9310× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,804 | 8,490 | 0.8014× | 0.82× | ✅ |
| timer | 184,132 | 274,538 | 0.6707× | 0.75× | ✅ |
| app | 128,594 | 139,531 | 0.9216× | 0.92× | ✅ |
| http2 | 19,075 | 21,457 | 0.8890× | 0.9× | ✅ |
| table | 221,516 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,377 | 0.9885× | 0.98× | ✅ |
| mysql | 50,582 | 51,604 | 0.9802× | 0.97× | ✅ |
| http-client | 34,437 | 37,461 | 0.9193× | 0.93× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,507 | 0.9905× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9193× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,566 | 109,083 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,774 | 16,801 | 0.9389× | 0.94295× | ✅ |
| http2-concurrent | 359,362 | 426,768 | 0.8421× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6467× | 0.67× | ✅ |
| upload | 416,846 | 1,260,400 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,499 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,106 | 26,654 | 0.8669× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,503 | 87,788 | 0.9512× | 0.96× | ✅ |
| dns | 228,683 | 233,902 | 0.9777× | 0.99× | ✅ |
| file | 103,586 | 129,520 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
