# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,747 | 0.8715× | 0.88× | ✅ |
| echo-1k | 16,820 | 18,701 | 0.8994× | 0.9× | ✅ |
| json | 21,980 | 23,609 | 0.9310× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.81× | ✅ |
| timer | 184,123 | 274,557 | 0.6706× | 0.68× | ✅ |
| app | 128,586 | 139,562 | 0.9213× | 0.92× | ✅ |
| http2 | 19,083 | 21,462 | 0.8892× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,582 | 51,604 | 0.9802× | 0.97× | ✅ |
| http-client | 34,441 | 37,459 | 0.9194× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,791 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,967 | 0.9279× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,080 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,050 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,774 | 16,792 | 0.9394× | 0.94× | ✅ |
| http2-concurrent | 358,988 | 426,575 | 0.8416× | 0.85× | ✅ |
| websocket-64k | 84,752 | 159,964 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.65× | ✅ |
| upload | 416,850 | 1,260,390 | 0.3307× | 0.34× | ✅ |
| static | 33,467 | 64,590 | 0.5181× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,960 | 21,499 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,110 | 26,646 | 0.8673× | 0.87× | ✅ |
| sqlite | 23,513 | 25,853 | 0.9095× | 0.91× | ✅ |
| curl | 83,652 | 87,647 | 0.9544× | 0.96× | ✅ |
| dns | 229,492 | 233,721 | 0.9819× | 0.99× | ✅ |
| file | 103,584 | 129,520 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8326×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
