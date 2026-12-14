# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `479fe11` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,747 | 0.8859× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8288× | 0.82× | ✅ |
| timer | 206,565 | 274,754 | 0.7518× | 0.75185× | ✅ |
| app | 130,171 | 139,529 | 0.9329× | 0.92× | ✅ |
| http2 | 19,302 | 21,461 | 0.8994× | 0.92× | ✅ |
| table | 222,521 | 245,934 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,606 | 0.9856× | 0.97× | ✅ |
| http-client | 34,747 | 37,447 | 0.9279× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,154 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,017 | 16,802 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 363,514 | 426,767 | 0.8518× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,781 | 0.6604× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,401 | 0.3312× | 0.34× | ✅ |
| static | 33,282 | 64,422 | 0.5166× | 0.52× | ✅ |
| client | 19,017 | 20,187 | 0.9421× | 0.93× | ✅ |
| socket | 20,228 | 21,497 | 0.9410× | 0.93× | ✅ |
| pgsql | 23,391 | 26,636 | 0.8782× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,353 | 87,707 | 0.9618× | 0.96× | ✅ |
| dns | 230,816 | 233,602 | 0.9881× | 0.99× | ✅ |
| file | 103,853 | 129,438 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
