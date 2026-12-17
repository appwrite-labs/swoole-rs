# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,487 | 0.8296× | 0.82× | ✅ |
| timer | 206,296 | 274,534 | 0.7514× | 0.75185× | ✅ |
| app | 130,166 | 139,529 | 0.9329× | 0.92× | ✅ |
| http2 | 19,302 | 21,464 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,854 | 51,617 | 0.9852× | 0.97× | ✅ |
| http-client | 34,706 | 37,451 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,409 | 0.5008× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,823 | 109,084 | 0.9793× | 0.98× | ✅ |
| wss | 102,150 | 105,046 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,792 | 0.9536× | 0.94295× | ✅ |
| http2-concurrent | 363,525 | 426,575 | 0.8522× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,768 | 0.6608× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,387 | 0.3312× | 0.34× | ✅ |
| static | 33,282 | 64,422 | 0.5166× | 0.52× | ✅ |
| client | 19,016 | 20,186 | 0.9421× | 0.93× | ✅ |
| socket | 20,217 | 21,498 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,391 | 26,642 | 0.8780× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,394 | 87,717 | 0.9621× | 0.96× | ✅ |
| dns | 231,367 | 233,856 | 0.9894× | 0.99× | ✅ |
| file | 103,933 | 129,525 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
