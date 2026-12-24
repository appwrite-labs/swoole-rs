# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,490 | 0.8010× | 0.82× | ✅ |
| timer | 184,127 | 274,543 | 0.6707× | 0.75× | ✅ |
| app | 128,597 | 139,515 | 0.9217× | 0.92× | ✅ |
| http2 | 19,077 | 21,457 | 0.8891× | 0.9× | ✅ |
| table | 221,516 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,344 | 0.9897× | 0.98× | ✅ |
| mysql | 50,582 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,442 | 37,476 | 0.9190× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,778 | 16,802 | 0.9391× | 0.94295× | ✅ |
| http2-concurrent | 359,265 | 426,763 | 0.8418× | 0.85× | ✅ |
| websocket-64k | 84,757 | 159,959 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,775 | 0.6468× | 0.67× | ✅ |
| upload | 416,860 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,718 | 0.5183× | 0.52× | ✅ |
| client | 18,758 | 20,189 | 0.9291× | 0.93× | ✅ |
| socket | 19,960 | 21,502 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,109 | 26,644 | 0.8673× | 0.88× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.92× | ✅ |
| curl | 83,849 | 87,776 | 0.9553× | 0.96× | ✅ |
| dns | 229,873 | 233,989 | 0.9824× | 0.99× | ✅ |
| file | 103,583 | 129,506 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
