# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,487 | 0.8290× | 0.82× | ✅ |
| timer | 206,378 | 274,519 | 0.7518× | 0.75185× | ✅ |
| app | 130,157 | 139,435 | 0.9335× | 0.92× | ✅ |
| http2 | 19,295 | 21,461 | 0.8991× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,854 | 51,606 | 0.9854× | 0.97× | ✅ |
| http-client | 34,752 | 37,445 | 0.9281× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,397 | 0.5014× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,018 | 16,804 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 362,744 | 426,768 | 0.8500× | 0.85× | ✅ |
| websocket-64k | 84,992 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,784 | 0.6600× | 0.67314× | ✅ |
| upload | 417,468 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,387 | 64,527 | 0.5174× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,381 | 26,651 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,777 | 25,857 | 0.9195× | 0.92× | ✅ |
| curl | 84,305 | 87,703 | 0.9612× | 0.96× | ✅ |
| dns | 231,597 | 233,574 | 0.9915× | 0.99× | ✅ |
| file | 103,834 | 129,439 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
