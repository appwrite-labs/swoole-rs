# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.91× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,804 | 8,489 | 0.8015× | 0.82× | ✅ |
| timer | 184,120 | 274,549 | 0.6706× | 0.75× | ✅ |
| app | 128,582 | 139,552 | 0.9214× | 0.92× | ✅ |
| http2 | 19,076 | 21,457 | 0.8890× | 0.9× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,995 | 33,347 | 0.9894× | 0.98× | ✅ |
| mysql | 50,582 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,437 | 37,480 | 0.9188× | 0.93× | ✅ |
| gzip | 194,006 | 197,580 | 0.9819× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9191× | 0.95× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,059 | 0.9701× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,793 | 0.9394× | 0.94295× | ✅ |
| http2-concurrent | 358,864 | 426,576 | 0.8413× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.67× | ✅ |
| upload | 416,846 | 1,260,390 | 0.3307× | 0.34× | ✅ |
| static | 33,470 | 64,613 | 0.5180× | 0.52× | ✅ |
| client | 18,755 | 20,189 | 0.9290× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,110 | 26,653 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,509 | 87,786 | 0.9513× | 0.96× | ✅ |
| dns | 229,586 | 233,812 | 0.9819× | 0.99× | ✅ |
| file | 103,589 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
