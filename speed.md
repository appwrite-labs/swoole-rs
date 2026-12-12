# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,615 | 0.9406× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,487 | 0.8296× | 0.82× | ✅ |
| timer | 206,305 | 274,538 | 0.7515× | 0.75185× | ✅ |
| app | 130,166 | 139,559 | 0.9327× | 0.92× | ✅ |
| http2 | 19,300 | 21,455 | 0.8996× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,346 | 0.9894× | 0.98× | ✅ |
| mysql | 50,869 | 51,615 | 0.9856× | 0.97× | ✅ |
| http-client | 34,736 | 37,446 | 0.9276× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,076 | 0.9793× | 0.98× | ✅ |
| wss | 102,154 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,013 | 16,806 | 0.9528× | 0.94295× | ✅ |
| http2-concurrent | 363,458 | 426,768 | 0.8517× | 0.85× | ✅ |
| websocket-64k | 84,993 | 159,972 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,785 | 0.6599× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,275 | 64,415 | 0.5166× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9410× | 0.93× | ✅ |
| pgsql | 23,384 | 26,655 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,781 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,278 | 87,707 | 0.9609× | 0.96× | ✅ |
| dns | 231,856 | 233,941 | 0.9911× | 0.99× | ✅ |
| file | 103,838 | 129,438 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
