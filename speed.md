# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,800 | 8,489 | 0.8010× | 0.82× | ✅ |
| timer | 184,280 | 274,935 | 0.6703× | 0.75× | ✅ |
| app | 128,583 | 139,603 | 0.9211× | 0.92× | ✅ |
| http2 | 19,074 | 21,457 | 0.8889× | 0.9× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,995 | 33,346 | 0.9895× | 0.98× | ✅ |
| mysql | 50,580 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,442 | 37,476 | 0.9190× | 0.93× | ✅ |
| gzip | 194,011 | 197,583 | 0.9819× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,084 | 0.9769× | 0.98× | ✅ |
| wss | 101,916 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,793 | 0.9393× | 0.94295× | ✅ |
| http2-concurrent | 359,060 | 426,575 | 0.8417× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.67× | ✅ |
| upload | 416,850 | 1,260,392 | 0.3307× | 0.34× | ✅ |
| static | 33,539 | 64,682 | 0.5185× | 0.52× | ✅ |
| client | 18,760 | 20,190 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9282× | 0.93× | ✅ |
| pgsql | 23,109 | 26,651 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,509 | 25,853 | 0.9093× | 0.92× | ✅ |
| curl | 83,665 | 87,784 | 0.9531× | 0.96× | ✅ |
| dns | 229,181 | 233,811 | 0.9802× | 0.99× | ✅ |
| file | 103,582 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
