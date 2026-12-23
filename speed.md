# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,980 | 23,606 | 0.9311× | 0.95× | ✅ |
| service-health | 16,349 | 18,369 | 0.8900× | 0.91× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.82× | ✅ |
| timer | 184,181 | 274,518 | 0.6709× | 0.75× | ✅ |
| app | 128,584 | 139,563 | 0.9213× | 0.92× | ✅ |
| http2 | 19,078 | 21,459 | 0.8890× | 0.9× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,578 | 51,613 | 0.9800× | 0.97× | ✅ |
| http-client | 34,431 | 37,452 | 0.9193× | 0.93× | ✅ |
| gzip | 194,006 | 197,580 | 0.9819× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,410 | 0.4785× | 0.5× | ✅ |
| udp | 7,496 | 8,164 | 0.9182× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,565 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,802 | 0.9391× | 0.94295× | ✅ |
| http2-concurrent | 359,103 | 426,767 | 0.8415× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,951 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,765 | 0.6474× | 0.67× | ✅ |
| upload | 416,848 | 1,260,399 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,698 | 0.5185× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,497 | 0.9285× | 0.93× | ✅ |
| pgsql | 23,106 | 26,644 | 0.8672× | 0.88× | ✅ |
| sqlite | 23,513 | 25,848 | 0.9097× | 0.92× | ✅ |
| curl | 83,421 | 87,784 | 0.9503× | 0.96× | ✅ |
| dns | 229,503 | 233,776 | 0.9817× | 0.99× | ✅ |
| file | 103,602 | 129,522 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8324×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
