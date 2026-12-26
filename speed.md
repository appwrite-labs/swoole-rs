# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,697 | 0.8996× | 0.91× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.95× | ✅ |
| service-health | 16,348 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,804 | 8,490 | 0.8014× | 0.82× | ✅ |
| timer | 184,160 | 274,475 | 0.6710× | 0.75× | ✅ |
| app | 128,560 | 139,573 | 0.9211× | 0.92× | ✅ |
| http2 | 19,079 | 21,457 | 0.8892× | 0.9× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,582 | 51,617 | 0.9800× | 0.97× | ✅ |
| http-client | 34,433 | 37,473 | 0.9189× | 0.93× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,780 | 16,806 | 0.9390× | 0.94295× | ✅ |
| http2-concurrent | 359,005 | 426,768 | 0.8412× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,963 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.67× | ✅ |
| upload | 416,850 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,689 | 0.5186× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,499 | 0.9282× | 0.93× | ✅ |
| pgsql | 23,109 | 26,651 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.92× | ✅ |
| curl | 83,658 | 87,787 | 0.9530× | 0.96× | ✅ |
| dns | 229,466 | 233,541 | 0.9825× | 0.99× | ✅ |
| file | 103,579 | 129,520 | 0.7997× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
