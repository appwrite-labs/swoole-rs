# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,976 | 23,618 | 0.9305× | 0.95× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.91× | ✅ |
| websocket | 6,800 | 8,489 | 0.8010× | 0.82× | ✅ |
| timer | 184,142 | 274,548 | 0.6707× | 0.75× | ✅ |
| app | 128,586 | 139,501 | 0.9218× | 0.92× | ✅ |
| http2 | 19,076 | 21,464 | 0.8888× | 0.9× | ✅ |
| table | 221,008 | 245,934 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,346 | 0.9895× | 0.98× | ✅ |
| mysql | 50,575 | 51,613 | 0.9799× | 0.97× | ✅ |
| http-client | 34,431 | 37,452 | 0.9193× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,410 | 0.4785× | 0.5× | ✅ |
| udp | 7,496 | 8,164 | 0.9182× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,560 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,915 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,806 | 0.9386× | 0.94295× | ✅ |
| http2-concurrent | 358,780 | 426,763 | 0.8407× | 0.85× | ✅ |
| websocket-64k | 84,756 | 159,951 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,765 | 0.6472× | 0.67× | ✅ |
| upload | 416,858 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,568 | 64,720 | 0.5187× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,497 | 0.9285× | 0.93× | ✅ |
| pgsql | 23,111 | 26,643 | 0.8674× | 0.88× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.92× | ✅ |
| curl | 83,668 | 87,640 | 0.9547× | 0.96× | ✅ |
| dns | 229,490 | 233,769 | 0.9817× | 0.99× | ✅ |
| file | 103,602 | 129,519 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
