# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,980 | 23,615 | 0.9308× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,805 | 8,490 | 0.8015× | 0.82× | ✅ |
| timer | 184,162 | 274,544 | 0.6708× | 0.75× | ✅ |
| app | 128,592 | 139,507 | 0.9218× | 0.92× | ✅ |
| http2 | 19,077 | 21,457 | 0.8891× | 0.9× | ✅ |
| table | 221,008 | 245,931 | 0.8987× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,998 | 33,346 | 0.9896× | 0.98× | ✅ |
| mysql | 50,578 | 51,616 | 0.9799× | 0.97× | ✅ |
| http-client | 34,435 | 37,474 | 0.9189× | 0.93× | ✅ |
| gzip | 194,367 | 197,584 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,083 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,780 | 16,801 | 0.9392× | 0.94295× | ✅ |
| http2-concurrent | 358,893 | 426,768 | 0.8410× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,959 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6467× | 0.67× | ✅ |
| upload | 416,864 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,604 | 64,747 | 0.5190× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,959 | 21,499 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,110 | 26,651 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,503 | 87,710 | 0.9520× | 0.96× | ✅ |
| dns | 229,155 | 233,866 | 0.9799× | 0.99× | ✅ |
| file | 103,592 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
