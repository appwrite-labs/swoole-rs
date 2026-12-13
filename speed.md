# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,212 | 23,615 | 0.9406× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,251 | 274,485 | 0.7514× | 0.75185× | ✅ |
| app | 130,175 | 139,552 | 0.9328× | 0.92× | ✅ |
| http2 | 19,301 | 21,461 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,851 | 51,618 | 0.9851× | 0.97× | ✅ |
| http-client | 34,710 | 37,447 | 0.9269× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,397 | 0.5014× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,149 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,018 | 16,797 | 0.9536× | 0.94295× | ✅ |
| http2-concurrent | 362,758 | 426,768 | 0.8500× | 0.85× | ✅ |
| websocket-64k | 84,993 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,784 | 0.6602× | 0.67314× | ✅ |
| upload | 417,472 | 1,260,400 | 0.3312× | 0.34× | ✅ |
| static | 33,358 | 64,498 | 0.5172× | 0.52× | ✅ |
| client | 19,017 | 20,190 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,381 | 26,641 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,777 | 25,848 | 0.9199× | 0.92× | ✅ |
| curl | 84,278 | 87,650 | 0.9615× | 0.96× | ✅ |
| dns | 231,378 | 233,967 | 0.9889× | 0.99× | ✅ |
| file | 103,839 | 129,429 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
