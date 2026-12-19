# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,579 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8288× | 0.82× | ✅ |
| timer | 206,292 | 274,541 | 0.7514× | 0.75185× | ✅ |
| app | 130,194 | 139,553 | 0.9329× | 0.92× | ✅ |
| http2 | 19,295 | 21,459 | 0.8992× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,856 | 51,617 | 0.9853× | 0.97× | ✅ |
| http-client | 34,692 | 37,452 | 0.9263× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,793 | 0.9536× | 0.94295× | ✅ |
| http2-concurrent | 363,445 | 426,575 | 0.8520× | 0.85× | ✅ |
| websocket-64k | 84,988 | 159,951 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6607× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,511 | 64,622 | 0.5186× | 0.52× | ✅ |
| client | 19,017 | 20,190 | 0.9419× | 0.93× | ✅ |
| socket | 20,217 | 21,497 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,384 | 26,643 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,780 | 25,844 | 0.9201× | 0.92× | ✅ |
| curl | 84,184 | 87,642 | 0.9605× | 0.96× | ✅ |
| dns | 231,253 | 233,816 | 0.9890× | 0.99× | ✅ |
| file | 103,940 | 129,516 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
