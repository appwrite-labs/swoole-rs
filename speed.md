# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,979 | 23,618 | 0.9306× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,801 | 8,490 | 0.8010× | 0.82× | ✅ |
| timer | 184,143 | 274,562 | 0.6707× | 0.75× | ✅ |
| app | 128,590 | 139,565 | 0.9214× | 0.92× | ✅ |
| http2 | 19,080 | 21,458 | 0.8892× | 0.9× | ✅ |
| table | 221,008 | 245,934 | 0.8986× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,578 | 51,613 | 0.9799× | 0.97× | ✅ |
| http-client | 34,441 | 37,473 | 0.9191× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9389× | 0.94295× | ✅ |
| http2-concurrent | 359,119 | 426,767 | 0.8415× | 0.85× | ✅ |
| websocket-64k | 84,754 | 159,964 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.67× | ✅ |
| upload | 416,850 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,689 | 0.5186× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,498 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,102 | 26,647 | 0.8670× | 0.88× | ✅ |
| sqlite | 23,509 | 25,857 | 0.9092× | 0.92× | ✅ |
| curl | 83,848 | 87,708 | 0.9560× | 0.96× | ✅ |
| dns | 229,376 | 233,735 | 0.9814× | 0.99× | ✅ |
| file | 103,602 | 129,518 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
