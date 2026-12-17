# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,212 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,580 | 18,369 | 0.9026× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8288× | 0.82× | ✅ |
| timer | 206,288 | 274,555 | 0.7514× | 0.75185× | ✅ |
| app | 130,182 | 139,580 | 0.9327× | 0.92× | ✅ |
| http2 | 19,298 | 21,457 | 0.8994× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,615 | 0.9854× | 0.97× | ✅ |
| http-client | 34,705 | 37,447 | 0.9268× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,397 | 0.5014× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,790 | 0.9537× | 0.94295× | ✅ |
| http2-concurrent | 363,546 | 426,575 | 0.8522× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,781 | 0.6603× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,390 | 0.3312× | 0.34× | ✅ |
| static | 33,358 | 64,498 | 0.5172× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,228 | 21,497 | 0.9410× | 0.93× | ✅ |
| pgsql | 23,377 | 26,645 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,777 | 25,848 | 0.9199× | 0.92× | ✅ |
| curl | 84,344 | 87,776 | 0.9609× | 0.96× | ✅ |
| dns | 231,120 | 233,673 | 0.9891× | 0.99× | ✅ |
| file | 103,861 | 129,430 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
