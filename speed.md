# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8858× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8291× | 0.82× | ✅ |
| timer | 206,287 | 274,535 | 0.7514× | 0.75185× | ✅ |
| app | 130,145 | 139,581 | 0.9324× | 0.92× | ✅ |
| http2 | 19,295 | 21,461 | 0.8991× | 0.92× | ✅ |
| table | 222,521 | 245,934 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,606 | 0.9856× | 0.97× | ✅ |
| http-client | 34,747 | 37,447 | 0.9279× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,397 | 0.5014× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,075 | 0.9793× | 0.98× | ✅ |
| wss | 102,154 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,801 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 363,118 | 426,767 | 0.8509× | 0.85× | ✅ |
| websocket-64k | 84,992 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,784 | 0.6602× | 0.67314× | ✅ |
| upload | 417,458 | 1,260,396 | 0.3312× | 0.34× | ✅ |
| static | 33,340 | 64,480 | 0.5171× | 0.52× | ✅ |
| client | 19,016 | 20,186 | 0.9421× | 0.93× | ✅ |
| socket | 20,222 | 21,496 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,382 | 26,641 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,781 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,216 | 87,486 | 0.9626× | 0.96× | ✅ |
| dns | 231,590 | 233,995 | 0.9897× | 0.99× | ✅ |
| file | 103,833 | 129,430 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
