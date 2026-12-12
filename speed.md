# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,213 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,284 | 274,484 | 0.7515× | 0.75185× | ✅ |
| app | 130,174 | 139,531 | 0.9329× | 0.92× | ✅ |
| http2 | 19,298 | 21,456 | 0.8994× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,346 | 0.9894× | 0.98× | ✅ |
| mysql | 50,860 | 51,615 | 0.9854× | 0.97× | ✅ |
| http-client | 34,705 | 37,450 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,159 | 105,059 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,799 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 363,311 | 426,768 | 0.8513× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,781 | 0.6603× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,400 | 0.3312× | 0.34× | ✅ |
| static | 33,351 | 64,520 | 0.5169× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,232 | 21,500 | 0.9410× | 0.93× | ✅ |
| pgsql | 23,382 | 26,646 | 0.8775× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9196× | 0.92× | ✅ |
| curl | 84,294 | 87,784 | 0.9602× | 0.96× | ✅ |
| dns | 231,412 | 233,900 | 0.9894× | 0.99× | ✅ |
| file | 103,835 | 129,443 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
