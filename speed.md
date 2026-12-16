# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,490 | 0.8287× | 0.82× | ✅ |
| timer | 206,292 | 274,657 | 0.7511× | 0.75185× | ✅ |
| app | 130,222 | 139,513 | 0.9334× | 0.92× | ✅ |
| http2 | 19,299 | 21,458 | 0.8994× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,346 | 0.9896× | 0.98× | ✅ |
| mysql | 50,857 | 51,618 | 0.9852× | 0.97× | ✅ |
| http-client | 34,742 | 37,449 | 0.9277× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,059 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,801 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 363,079 | 426,768 | 0.8508× | 0.85× | ✅ |
| websocket-64k | 84,988 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,781 | 0.6604× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,358 | 64,498 | 0.5172× | 0.52× | ✅ |
| client | 19,017 | 20,190 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,391 | 26,652 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,788 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,366 | 87,704 | 0.9619× | 0.96× | ✅ |
| dns | 231,401 | 233,740 | 0.9900× | 0.99× | ✅ |
| file | 103,862 | 129,439 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
