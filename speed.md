# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,976 | 23,618 | 0.9305× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,487 | 0.8013× | 0.81× | ✅ |
| timer | 184,175 | 274,568 | 0.6708× | 0.68× | ✅ |
| app | 128,571 | 139,554 | 0.9213× | 0.92× | ✅ |
| http2 | 19,066 | 21,461 | 0.8884× | 0.89× | ✅ |
| table | 221,004 | 245,931 | 0.8986× | 0.91× | ✅ |
| channel | 92,175 | 101,713 | 0.9062× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,578 | 51,617 | 0.9799× | 0.97× | ✅ |
| http-client | 34,438 | 37,472 | 0.9190× | 0.92× | ✅ |
| gzip | 194,367 | 197,580 | 0.9837× | 0.99× | ✅ |
| websocket-deflate | 179,795 | 181,507 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,608 | 4,968 | 0.9276× | 0.93× | ✅ |
| tcp-eof | 4,981 | 10,398 | 0.4791× | 0.48× | ✅ |
| udp | 7,504 | 8,163 | 0.9192× | 0.92× | ✅ |
| connect | 18,290 | 20,399 | 0.8966× | 0.89714× | ✅ |
| https | 106,566 | 109,072 | 0.9770× | 0.98× | ✅ |
| wss | 101,920 | 105,049 | 0.9702× | 0.97× | ✅ |
| atomic | 50,849 | 51,695 | 0.9836× | 0.98× | ✅ |
| process-mode | 15,780 | 16,801 | 0.9392× | 0.94× | ✅ |
| http2-concurrent | 359,079 | 426,768 | 0.8414× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,854 | 16,771 | 0.6472× | 0.65× | ✅ |
| upload | 416,850 | 1,260,394 | 0.3307× | 0.34× | ✅ |
| static | 33,467 | 64,610 | 0.5180× | 0.52× | ✅ |
| client | 18,760 | 20,190 | 0.9292× | 0.93× | ✅ |
| socket | 19,961 | 21,503 | 0.9283× | 0.93× | ✅ |
| pgsql | 23,111 | 26,652 | 0.8672× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,873 | 87,710 | 0.9562× | 0.96× | ✅ |
| dns | 229,467 | 233,471 | 0.9829× | 0.99× | ✅ |
| file | 103,619 | 129,516 | 0.8001× | 0.79× | ✅ |

Geometric mean 0.8325×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
