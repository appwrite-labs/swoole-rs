# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ee70b65` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,489 | 0.8293× | 0.82× | ✅ |
| timer | 206,308 | 274,526 | 0.7515× | 0.75185× | ✅ |
| app | 130,169 | 139,546 | 0.9328× | 0.92× | ✅ |
| http2 | 19,299 | 21,458 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,846 | 51,613 | 0.9851× | 0.97× | ✅ |
| http-client | 34,706 | 37,449 | 0.9268× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9753× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,823 | 109,076 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,793 | 0.9535× | 0.94295× | ✅ |
| http2-concurrent | 363,577 | 426,575 | 0.8523× | 0.85× | ✅ |
| websocket-64k | 84,988 | 159,951 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,765 | 0.6610× | 0.67314× | ✅ |
| upload | 417,482 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,558 | 64,698 | 0.5187× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,216 | 21,493 | 0.9406× | 0.93× | ✅ |
| pgsql | 23,382 | 26,653 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,777 | 25,857 | 0.9195× | 0.92× | ✅ |
| curl | 84,386 | 87,796 | 0.9612× | 0.96× | ✅ |
| dns | 231,139 | 234,121 | 0.9873× | 0.99× | ✅ |
| file | 103,924 | 129,526 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
