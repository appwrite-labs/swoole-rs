# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7cb1549` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,724 | 15,751 | 0.8713× | 0.88× | ✅ |
| echo-1k | 16,815 | 18,701 | 0.8992× | 0.9× | ✅ |
| json | 21,976 | 23,609 | 0.9308× | 0.94× | ✅ |
| service-health | 16,344 | 18,372 | 0.8896× | 0.89× | ✅ |
| websocket | 6,801 | 8,485 | 0.8014× | 0.81× | ✅ |
| timer | 184,239 | 274,528 | 0.6711× | 0.68× | ✅ |
| app | 128,578 | 139,564 | 0.9213× | 0.92× | ✅ |
| http2 | 19,084 | 21,461 | 0.8892× | 0.89× | ✅ |
| table | 221,516 | 245,931 | 0.9007× | 0.91× | ✅ |
| channel | 92,176 | 101,713 | 0.9062× | 0.9× | ✅ |
| connect | 18,294 | 20,395 | 0.8970× | 0.89714× | ✅ |
| https | 106,570 | 109,075 | 0.9770× | 0.98× | ✅ |
| wss | 101,916 | 105,046 | 0.9702× | 0.97× | ✅ |
| atomic | 50,845 | 51,698 | 0.9835× | 0.98× | ✅ |
| process-mode | 15,775 | 16,802 | 0.9389× | 0.94× | ✅ |
| http2-concurrent | 358,921 | 426,768 | 0.8410× | 0.85× | ✅ |
| websocket-64k | 84,751 | 159,963 | 0.5298× | 0.53× | ✅ |
| websocket-fragmented | 10,854 | 16,774 | 0.6470× | 0.65× | ✅ |
| upload | 416,864 | 1,260,398 | 0.3307× | 0.34× | ✅ |
| static | 33,539 | 64,682 | 0.5185× | 0.52× | ✅ |
| client | 18,760 | 20,189 | 0.9292× | 0.93× | ✅ |
| socket | 19,955 | 21,502 | 0.9281× | 0.93× | ✅ |
| pgsql | 23,106 | 26,653 | 0.8669× | 0.87× | ✅ |
| sqlite | 23,513 | 25,857 | 0.9093× | 0.91× | ✅ |
| curl | 83,624 | 87,650 | 0.9541× | 0.96× | ✅ |
| dns | 229,258 | 234,214 | 0.9788× | 0.99× | ✅ |
| file | 103,585 | 129,516 | 0.7998× | 0.79× | ✅ |

Geometric mean 0.8193×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
