# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.95× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.91× | ✅ |
| websocket | 6,801 | 8,489 | 0.8011× | 0.82× | ✅ |
| timer | 184,165 | 274,528 | 0.6708× | 0.75× | ✅ |
| app | 128,566 | 139,581 | 0.9211× | 0.92× | ✅ |
| http2 | 19,077 | 21,457 | 0.8891× | 0.9× | ✅ |
| table | 221,516 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,350 | 0.9893× | 0.98× | ✅ |
| mysql | 50,573 | 51,617 | 0.9798× | 0.97× | ✅ |
| http-client | 34,432 | 37,473 | 0.9189× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,075 | 0.9769× | 0.98× | ✅ |
| wss | 101,916 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,792 | 0.9395× | 0.94295× | ✅ |
| http2-concurrent | 358,996 | 426,575 | 0.8416× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,964 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.67× | ✅ |
| upload | 416,850 | 1,260,387 | 0.3307× | 0.34× | ✅ |
| static | 33,604 | 64,747 | 0.5190× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,502 | 0.9280× | 0.93× | ✅ |
| pgsql | 23,109 | 26,652 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,352 | 87,708 | 0.9503× | 0.96× | ✅ |
| dns | 229,343 | 234,183 | 0.9793× | 0.99× | ✅ |
| file | 103,583 | 129,517 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
