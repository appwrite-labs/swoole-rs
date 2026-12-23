# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.89× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.91× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,801 | 8,487 | 0.8013× | 0.82× | ✅ |
| timer | 184,322 | 274,678 | 0.6710× | 0.75× | ✅ |
| app | 128,590 | 139,558 | 0.9214× | 0.92× | ✅ |
| http2 | 19,083 | 21,462 | 0.8892× | 0.9× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,350 | 0.9894× | 0.98× | ✅ |
| mysql | 50,582 | 51,617 | 0.9800× | 0.97× | ✅ |
| http-client | 34,433 | 37,476 | 0.9188× | 0.93× | ✅ |
| gzip | 194,372 | 197,583 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.5× | ✅ |
| udp | 7,503 | 8,164 | 0.9191× | 0.95× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,067 | 0.9771× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,789 | 0.9396× | 0.94295× | ✅ |
| http2-concurrent | 359,066 | 426,575 | 0.8417× | 0.85× | ✅ |
| websocket-64k | 84,754 | 159,960 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,849 | 16,771 | 0.6469× | 0.67× | ✅ |
| upload | 416,850 | 1,260,391 | 0.3307× | 0.34× | ✅ |
| static | 33,488 | 64,631 | 0.5181× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,105 | 26,655 | 0.8668× | 0.88× | ✅ |
| sqlite | 23,509 | 25,853 | 0.9093× | 0.92× | ✅ |
| curl | 83,650 | 87,707 | 0.9537× | 0.96× | ✅ |
| dns | 229,259 | 233,554 | 0.9816× | 0.99× | ✅ |
| file | 103,602 | 129,521 | 0.7999× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
