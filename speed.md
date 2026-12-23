# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,490 | 0.8010× | 0.82× | ✅ |
| timer | 184,176 | 274,516 | 0.6709× | 0.75× | ✅ |
| app | 128,700 | 139,519 | 0.9225× | 0.92× | ✅ |
| http2 | 19,077 | 21,459 | 0.8890× | 0.9× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,350 | 0.9895× | 0.98× | ✅ |
| mysql | 50,573 | 51,617 | 0.9798× | 0.97× | ✅ |
| http-client | 34,426 | 37,449 | 0.9193× | 0.93× | ✅ |
| gzip | 194,367 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,410 | 0.4785× | 0.5× | ✅ |
| udp | 7,496 | 8,163 | 0.9182× | 0.95× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,565 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,059 | 0.9701× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9388× | 0.94295× | ✅ |
| http2-concurrent | 358,874 | 426,763 | 0.8409× | 0.85× | ✅ |
| websocket-64k | 84,756 | 159,951 | 0.5299× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,765 | 0.6472× | 0.67× | ✅ |
| upload | 416,858 | 1,260,399 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,698 | 0.5185× | 0.52× | ✅ |
| client | 18,755 | 20,189 | 0.9290× | 0.93× | ✅ |
| socket | 19,960 | 21,497 | 0.9285× | 0.93× | ✅ |
| pgsql | 23,109 | 26,650 | 0.8671× | 0.88× | ✅ |
| sqlite | 23,509 | 25,857 | 0.9092× | 0.92× | ✅ |
| curl | 83,685 | 87,571 | 0.9556× | 0.96× | ✅ |
| dns | 229,420 | 233,692 | 0.9817× | 0.99× | ✅ |
| file | 103,600 | 129,526 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
