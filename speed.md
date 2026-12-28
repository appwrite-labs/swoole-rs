# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `4509d85` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,751 | 0.8710× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,800 | 8,487 | 0.8012× | 0.81× | ✅ |
| timer | 184,159 | 274,540 | 0.6708× | 0.68× | ✅ |
| app | 128,590 | 139,571 | 0.9213× | 0.92× | ✅ |
| http2 | 19,085 | 21,462 | 0.8893× | 0.89× | ✅ |
| table | 221,520 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,709 | 0.9063× | 0.9× | ✅ |
| task | 32,994 | 33,349 | 0.9894× | 0.98× | ✅ |
| mysql | 50,570 | 51,611 | 0.9798× | 0.97× | ✅ |
| http-client | 34,437 | 37,473 | 0.9190× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,504 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,503 | 8,164 | 0.9191× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,083 | 0.9769× | 0.98× | ✅ |
| wss | 101,916 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,698 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,775 | 16,806 | 0.9387× | 0.94× | ✅ |
| http2-concurrent | 359,407 | 426,768 | 0.8422× | 0.85× | ✅ |
| websocket-64k | 84,755 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,849 | 16,774 | 0.6468× | 0.65× | ✅ |
| upload | 416,850 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,546 | 64,718 | 0.5183× | 0.52× | ✅ |
| client | 18,760 | 20,186 | 0.9294× | 0.93× | ✅ |
| socket | 19,955 | 21,502 | 0.9281× | 0.93× | ✅ |
| pgsql | 23,110 | 26,650 | 0.8672× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,609 | 87,603 | 0.9544× | 0.96× | ✅ |
| dns | 229,499 | 233,723 | 0.9819× | 0.99× | ✅ |
| file | 103,592 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
