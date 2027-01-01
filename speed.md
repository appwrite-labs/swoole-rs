# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,980 | 23,606 | 0.9311× | 0.94× | ✅ |
| service-health | 16,348 | 18,372 | 0.8898× | 0.89× | ✅ |
| websocket | 6,805 | 8,485 | 0.8020× | 0.81× | ✅ |
| timer | 184,132 | 274,538 | 0.6707× | 0.68× | ✅ |
| app | 128,556 | 139,530 | 0.9214× | 0.92× | ✅ |
| http2 | 19,079 | 21,457 | 0.8892× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,999 | 33,354 | 0.9894× | 0.98× | ✅ |
| mysql | 50,578 | 51,598 | 0.9802× | 0.97× | ✅ |
| http-client | 34,441 | 37,456 | 0.9195× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,294 | 20,399 | 0.8968× | 0.89714× | ✅ |
| https | 106,561 | 109,080 | 0.9769× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,774 | 16,793 | 0.9393× | 0.94× | ✅ |
| http2-concurrent | 358,853 | 426,576 | 0.8412× | 0.85× | ✅ |
| websocket-64k | 84,756 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,846 | 1,260,390 | 0.3307× | 0.34× | ✅ |
| static | 33,460 | 64,603 | 0.5179× | 0.52× | ✅ |
| client | 18,755 | 20,189 | 0.9289× | 0.93× | ✅ |
| socket | 19,960 | 21,503 | 0.9282× | 0.93× | ✅ |
| pgsql | 23,109 | 26,652 | 0.8671× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,570 | 87,788 | 0.9519× | 0.96× | ✅ |
| dns | 229,394 | 233,917 | 0.9807× | 0.99× | ✅ |
| file | 103,583 | 129,515 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
