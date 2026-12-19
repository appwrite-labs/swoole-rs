# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,615 | 0.9406× | 0.95× | ✅ |
| service-health | 16,579 | 18,369 | 0.9026× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8287× | 0.82× | ✅ |
| timer | 206,239 | 274,528 | 0.7512× | 0.75185× | ✅ |
| app | 130,169 | 139,500 | 0.9331× | 0.92× | ✅ |
| http2 | 19,298 | 21,459 | 0.8993× | 0.92× | ✅ |
| table | 223,476 | 245,931 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,347 | 0.9894× | 0.98× | ✅ |
| mysql | 50,860 | 51,613 | 0.9854× | 0.97× | ✅ |
| http-client | 34,706 | 37,452 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,801 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 363,117 | 426,768 | 0.8509× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,765 | 0.6610× | 0.67314× | ✅ |
| upload | 417,459 | 1,260,395 | 0.3312× | 0.34× | ✅ |
| static | 33,559 | 64,691 | 0.5188× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,217 | 21,497 | 0.9405× | 0.93× | ✅ |
| pgsql | 23,389 | 26,651 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,389 | 87,798 | 0.9612× | 0.96× | ✅ |
| dns | 231,275 | 233,564 | 0.9902× | 0.99× | ✅ |
| file | 103,929 | 129,530 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8454×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
