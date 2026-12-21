# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ee70b65` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,487 | 0.8289× | 0.82× | ✅ |
| timer | 206,283 | 274,549 | 0.7514× | 0.75185× | ✅ |
| app | 130,180 | 139,504 | 0.9332× | 0.92× | ✅ |
| http2 | 19,301 | 21,458 | 0.8995× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,857 | 51,604 | 0.9855× | 0.97× | ✅ |
| http-client | 34,709 | 37,448 | 0.9269× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,823 | 109,084 | 0.9793× | 0.98× | ✅ |
| wss | 102,153 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,013 | 16,804 | 0.9529× | 0.94295× | ✅ |
| http2-concurrent | 363,385 | 426,768 | 0.8515× | 0.85× | ✅ |
| websocket-64k | 84,995 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6608× | 0.67314× | ✅ |
| upload | 417,481 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,483 | 64,615 | 0.5182× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,382 | 26,651 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,780 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,304 | 87,659 | 0.9617× | 0.96× | ✅ |
| dns | 231,029 | 233,513 | 0.9894× | 0.99× | ✅ |
| file | 103,928 | 129,531 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
