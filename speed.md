# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,490 | 0.8287× | 0.82× | ✅ |
| timer | 206,291 | 274,526 | 0.7514× | 0.75185× | ✅ |
| app | 130,142 | 139,526 | 0.9327× | 0.92× | ✅ |
| http2 | 19,297 | 21,461 | 0.8992× | 0.92× | ✅ |
| table | 222,521 | 245,934 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,351 | 0.9894× | 0.98× | ✅ |
| mysql | 50,865 | 51,618 | 0.9854× | 0.97× | ✅ |
| http-client | 34,741 | 37,450 | 0.9277× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,076 | 0.9793× | 0.98× | ✅ |
| wss | 102,154 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,792 | 0.9536× | 0.94295× | ✅ |
| http2-concurrent | 363,445 | 426,575 | 0.8520× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,781 | 0.6603× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,385 | 0.3312× | 0.34× | ✅ |
| static | 33,380 | 64,520 | 0.5174× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,377 | 26,654 | 0.8771× | 0.92× | ✅ |
| sqlite | 23,777 | 25,857 | 0.9195× | 0.92× | ✅ |
| curl | 84,361 | 87,778 | 0.9611× | 0.96× | ✅ |
| dns | 231,029 | 233,959 | 0.9875× | 0.99× | ✅ |
| file | 103,839 | 129,439 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
