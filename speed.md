# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8858× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,212 | 23,618 | 0.9405× | 0.95× | ✅ |
| service-health | 16,574 | 18,372 | 0.9021× | 0.91× | ✅ |
| websocket | 7,039 | 8,485 | 0.8296× | 0.82× | ✅ |
| timer | 206,297 | 274,530 | 0.7515× | 0.75185× | ✅ |
| app | 130,161 | 139,548 | 0.9327× | 0.92× | ✅ |
| http2 | 19,301 | 21,462 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,865 | 51,618 | 0.9854× | 0.97× | ✅ |
| http-client | 34,737 | 37,446 | 0.9277× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,824 | 109,084 | 0.9793× | 0.98× | ✅ |
| wss | 102,159 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,799 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 363,335 | 426,768 | 0.8514× | 0.85× | ✅ |
| websocket-64k | 84,992 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,785 | 0.6600× | 0.67314× | ✅ |
| upload | 417,468 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,282 | 64,422 | 0.5166× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,223 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,382 | 26,653 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,781 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,096 | 87,779 | 0.9580× | 0.96× | ✅ |
| dns | 231,917 | 233,927 | 0.9914× | 0.99× | ✅ |
| file | 103,832 | 129,439 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
