# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `e385a00` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,947 | 15,751 | 0.8855× | 0.89× | ✅ |
| echo-1k | 17,045 | 18,701 | 0.9115× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9409× | 0.95× | ✅ |
| service-health | 16,585 | 18,372 | 0.9027× | 0.91× | ✅ |
| websocket | 7,031 | 8,489 | 0.8282× | 0.82× | ✅ |
| timer | 204,018 | 274,534 | 0.7431× | 0.75185× | ✅ |
| app | 130,113 | 139,533 | 0.9325× | 0.92× | ✅ |
| http2 | 19,310 | 21,463 | 0.8997× | 0.9× | ✅ |
| table | 221,694 | 245,931 | 0.9014× | 0.91× | ✅ |
| channel | 93,053 | 101,709 | 0.9149× | 0.9× | ✅ |
| task | 32,986 | 33,360 | 0.9888× | 0.98× | ✅ |
| mysql | 50,800 | 51,596 | 0.9846× | 0.97× | ✅ |
| http-client | 34,665 | 37,449 | 0.9257× | 0.93× | ✅ |
| gzip | 194,704 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,840 | 4,967 | 0.9746× | 0.96× | ✅ |
| tcp-eof | 5,208 | 10,410 | 0.5003× | 0.5× | ✅ |
| udp | 7,734 | 8,164 | 0.9473× | 0.95× | ✅ |
| connect | 18,616 | 20,399 | 0.9126× | 0.89714× | ✅ |
| https | 106,806 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,150 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,087 | 51,695 | 0.9882× | 0.98× | ✅ |
| process-mode | 16,003 | 16,799 | 0.9526× | 0.94295× | ✅ |
| http2-concurrent | 363,677 | 426,767 | 0.8522× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,951 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,073 | 16,765 | 0.6605× | 0.67× | ✅ |
| upload | 417,463 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,507 | 64,651 | 0.5183× | 0.52× | ✅ |
| client | 18,992 | 20,189 | 0.9407× | 0.93× | ✅ |
| socket | 20,202 | 21,496 | 0.9398× | 0.93× | ✅ |
| pgsql | 23,337 | 26,652 | 0.8756× | 0.88× | ✅ |
| sqlite | 23,771 | 25,857 | 0.9193× | 0.92× | ✅ |
| curl | 84,279 | 87,747 | 0.9605× | 0.96× | ✅ |
| dns | 231,707 | 233,574 | 0.9920× | 0.99× | ✅ |
| file | 103,841 | 129,527 | 0.8017× | 0.79× | ✅ |

Geometric mean 0.8446×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
