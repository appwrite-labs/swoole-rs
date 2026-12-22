# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `84d2502` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,952 | 15,747 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,058 | 18,697 | 0.9123× | 0.91× | ✅ |
| json | 22,216 | 23,606 | 0.9411× | 0.95× | ✅ |
| service-health | 16,583 | 18,372 | 0.9026× | 0.91× | ✅ |
| websocket | 7,041 | 8,485 | 0.8298× | 0.82× | ✅ |
| timer | 204,549 | 274,981 | 0.7439× | 0.75× | ✅ |
| app | 130,060 | 139,564 | 0.9319× | 0.92× | ✅ |
| http2 | 19,315 | 21,463 | 0.8999× | 0.9× | ✅ |
| table | 221,693 | 245,931 | 0.9014× | 0.91× | ✅ |
| channel | 93,052 | 101,709 | 0.9149× | 0.9× | ✅ |
| task | 32,991 | 33,359 | 0.9890× | 0.98× | ✅ |
| mysql | 50,819 | 51,608 | 0.9847× | 0.97× | ✅ |
| http-client | 34,653 | 37,449 | 0.9254× | 0.93× | ✅ |
| gzip | 194,704 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,089 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,217 | 10,410 | 0.5012× | 0.5× | ✅ |
| udp | 7,731 | 8,163 | 0.9471× | 0.95× | ✅ |
| connect | 18,616 | 20,399 | 0.9126× | 0.89714× | ✅ |
| https | 106,811 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,157 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,086 | 51,698 | 0.9882× | 0.98× | ✅ |
| process-mode | 16,002 | 16,804 | 0.9523× | 0.94295× | ✅ |
| http2-concurrent | 363,336 | 426,768 | 0.8514× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,090 | 16,765 | 0.6615× | 0.67× | ✅ |
| upload | 417,455 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,478 | 64,622 | 0.5181× | 0.52× | ✅ |
| client | 18,995 | 20,189 | 0.9409× | 0.93× | ✅ |
| socket | 20,201 | 21,497 | 0.9397× | 0.93× | ✅ |
| pgsql | 23,333 | 26,652 | 0.8755× | 0.88× | ✅ |
| sqlite | 23,771 | 25,857 | 0.9193× | 0.92× | ✅ |
| curl | 84,070 | 87,633 | 0.9593× | 0.96× | ✅ |
| dns | 230,776 | 233,701 | 0.9875× | 0.99× | ✅ |
| file | 103,830 | 129,525 | 0.8016× | 0.79× | ✅ |

Geometric mean 0.8446×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
