# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `89f2641` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.9× | ✅ |
| json | 21,980 | 23,618 | 0.9306× | 0.94× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,801 | 8,490 | 0.8010× | 0.81× | ✅ |
| timer | 184,169 | 274,574 | 0.6707× | 0.68× | ✅ |
| app | 128,590 | 139,569 | 0.9213× | 0.92× | ✅ |
| http2 | 19,076 | 21,457 | 0.8890× | 0.89× | ✅ |
| table | 221,008 | 245,931 | 0.8987× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,578 | 51,613 | 0.9799× | 0.97× | ✅ |
| http-client | 34,436 | 37,470 | 0.9190× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,561 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,914 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,806 | 0.9387× | 0.94× | ✅ |
| http2-concurrent | 359,005 | 426,768 | 0.8412× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,775 | 0.6468× | 0.65× | ✅ |
| upload | 416,846 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,510 | 64,653 | 0.5183× | 0.52× | ✅ |
| client | 18,759 | 20,186 | 0.9293× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,110 | 26,641 | 0.8674× | 0.87× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.91× | ✅ |
| curl | 83,519 | 87,775 | 0.9515× | 0.96× | ✅ |
| dns | 229,295 | 233,470 | 0.9821× | 0.99× | ✅ |
| file | 103,585 | 129,508 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
