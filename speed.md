# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9406× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8291× | 0.82× | ✅ |
| timer | 206,295 | 274,553 | 0.7514× | 0.75185× | ✅ |
| app | 130,123 | 139,539 | 0.9325× | 0.92× | ✅ |
| http2 | 19,296 | 21,461 | 0.8991× | 0.92× | ✅ |
| table | 222,516 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,865 | 51,618 | 0.9854× | 0.97× | ✅ |
| http-client | 34,702 | 37,446 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9753× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,738 | 8,164 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,075 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,792 | 0.9536× | 0.94295× | ✅ |
| http2-concurrent | 363,480 | 426,575 | 0.8521× | 0.85× | ✅ |
| websocket-64k | 84,993 | 159,968 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,781 | 0.6601× | 0.67314× | ✅ |
| upload | 417,470 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,351 | 64,491 | 0.5171× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,386 | 26,644 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,313 | 87,703 | 0.9613× | 0.96× | ✅ |
| dns | 231,396 | 233,799 | 0.9897× | 0.99× | ✅ |
| file | 103,860 | 129,438 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
