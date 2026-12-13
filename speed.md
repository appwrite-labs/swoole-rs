# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,580 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8288× | 0.82× | ✅ |
| timer | 206,344 | 274,494 | 0.7517× | 0.75185× | ✅ |
| app | 130,151 | 139,511 | 0.9329× | 0.92× | ✅ |
| http2 | 19,297 | 21,457 | 0.8993× | 0.92× | ✅ |
| table | 222,516 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,857 | 51,615 | 0.9853× | 0.97× | ✅ |
| http-client | 34,742 | 37,446 | 0.9278× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,154 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,792 | 0.9536× | 0.94295× | ✅ |
| http2-concurrent | 363,709 | 426,576 | 0.8526× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,784 | 0.6599× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,351 | 64,520 | 0.5169× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,382 | 26,652 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,356 | 87,641 | 0.9625× | 0.96× | ✅ |
| dns | 231,791 | 233,533 | 0.9925× | 0.99× | ✅ |
| file | 103,841 | 129,437 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
