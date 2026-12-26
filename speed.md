# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `df3c19d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.89× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.91× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.95× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.91× | ✅ |
| websocket | 6,800 | 8,489 | 0.8010× | 0.82× | ✅ |
| timer | 184,340 | 274,827 | 0.6708× | 0.75× | ✅ |
| app | 128,614 | 139,577 | 0.9215× | 0.92× | ✅ |
| http2 | 19,083 | 21,461 | 0.8892× | 0.9× | ✅ |
| table | 221,520 | 245,934 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,994 | 33,356 | 0.9891× | 0.98× | ✅ |
| mysql | 50,580 | 51,604 | 0.9801× | 0.97× | ✅ |
| http-client | 34,436 | 37,461 | 0.9193× | 0.93× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.96× | ✅ |
| tcp-eof | 4,981 | 10,397 | 0.4791× | 0.5× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.95× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,779 | 16,801 | 0.9392× | 0.94295× | ✅ |
| http2-concurrent | 358,977 | 426,768 | 0.8412× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,964 | 0.5298× | 0.54× | ✅ |
| websocket-fragmented | 10,854 | 16,774 | 0.6470× | 0.67× | ✅ |
| upload | 416,850 | 1,260,395 | 0.3307× | 0.34× | ✅ |
| static | 33,463 | 64,606 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,186 | 0.9294× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,111 | 26,652 | 0.8672× | 0.88× | ✅ |
| sqlite | 23,509 | 25,857 | 0.9092× | 0.92× | ✅ |
| curl | 83,847 | 87,708 | 0.9560× | 0.96× | ✅ |
| dns | 229,645 | 233,667 | 0.9828× | 0.99× | ✅ |
| file | 103,588 | 129,515 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
