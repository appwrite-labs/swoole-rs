# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d313e37` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,962 | 15,796 | 0.8839× | 0.89× | ✅ |
| echo-1k | 17,022 | 18,762 | 0.9073× | 0.91× | ✅ |
| json | 22,279 | 23,703 | 0.9399× | 0.95× | ✅ |
| service-health | 16,558 | 18,349 | 0.9024× | 0.91× | ✅ |
| websocket | 6,904 | 8,495 | 0.8127× | 0.81× | ✅ |
| timer | 206,297 | 329,409 | 0.6263× | 0.63× | ✅ |
| app | 130,480 | 141,702 | 0.9208× | 0.92× | ✅ |
| http2 | 19,853 | 21,365 | 0.9292× | 0.92× | ✅ |
| table | 222,573 | 247,158 | 0.9005× | 0.91× | ✅ |
| channel | 92,150 | 101,627 | 0.9067× | 0.9× | ✅ |
| task | 33,061 | 33,570 | 0.9848× | 0.98× | ✅ |
| mysql | 50,816 | 52,381 | 0.9701× | 0.97× | ✅ |
| http-client | 35,514 | 37,706 | 0.9419× | 0.93× | ✅ |
| gzip | 194,528 | 197,665 | 0.9841× | 0.99× | ✅ |
| websocket-deflate | 180,095 | 181,773 | 0.9908× | 0.99× | ✅ |
| tcp-length | 4,814 | 4,945 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,263 | 10,388 | 0.5066× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9512× | 0.95× | ✅ |
| connect | 18,306 | 20,601 | 0.8886× | 0.89× | ✅ |
| https | 106,646 | 109,367 | 0.9751× | 0.98× | ✅ |
| wss | 101,850 | 105,233 | 0.9679× | 0.97× | ✅ |
| atomic | 51,068 | 51,709 | 0.9876× | 0.98× | ✅ |
| process-mode | 15,896 | 17,839 | 0.8911× | 0.89× | ✅ |
| http2-concurrent | 358,688 | 422,452 | 0.8491× | 0.85× | ✅ |
| websocket-64k | 90,239 | 160,003 | 0.5640× | 0.57× | ✅ |
| websocket-fragmented | 12,167 | 17,410 | 0.6989× | 0.7× | ✅ |
| upload | 417,167 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,121 | 64,768 | 0.5114× | 0.52× | ✅ |
| client | 18,934 | 20,469 | 0.9250× | 0.93× | ✅ |
| socket | 20,140 | 21,776 | 0.9249× | 0.93× | ✅ |
| pgsql | 23,243 | 25,380 | 0.9158× | 0.92× | ✅ |
| sqlite | 23,829 | 25,929 | 0.9190× | 0.92× | ✅ |
| curl | 84,369 | 87,834 | 0.9606× | 0.97× | ✅ |
| dns | 231,137 | 234,567 | 0.9854× | 0.99× | ✅ |
| file | 110,293 | 140,059 | 0.7875× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
