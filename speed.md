# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8291× | 0.82× | ✅ |
| timer | 206,329 | 274,580 | 0.7514× | 0.75185× | ✅ |
| app | 130,155 | 139,530 | 0.9328× | 0.92× | ✅ |
| http2 | 19,304 | 21,463 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,856 | 51,613 | 0.9853× | 0.97× | ✅ |
| http-client | 34,702 | 37,451 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,059 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,801 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 363,474 | 426,768 | 0.8517× | 0.85× | ✅ |
| websocket-64k | 84,989 | 159,956 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6607× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,400 | 0.3312× | 0.34× | ✅ |
| static | 33,512 | 64,673 | 0.5182× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,217 | 21,493 | 0.9406× | 0.93× | ✅ |
| pgsql | 23,386 | 26,653 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,789 | 25,853 | 0.9201× | 0.92× | ✅ |
| curl | 84,334 | 87,718 | 0.9614× | 0.96× | ✅ |
| dns | 231,465 | 233,586 | 0.9909× | 0.99× | ✅ |
| file | 103,947 | 129,529 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
