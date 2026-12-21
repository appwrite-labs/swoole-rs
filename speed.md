# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ee70b65` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,615 | 0.9406× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,268 | 274,516 | 0.7514× | 0.75185× | ✅ |
| app | 130,154 | 139,527 | 0.9328× | 0.92× | ✅ |
| http2 | 19,299 | 21,459 | 0.8994× | 0.92× | ✅ |
| table | 223,481 | 245,931 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,359 | 0.9891× | 0.98× | ✅ |
| mysql | 50,856 | 51,608 | 0.9854× | 0.97× | ✅ |
| http-client | 34,705 | 37,448 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,076 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 362,979 | 426,768 | 0.8505× | 0.85× | ✅ |
| websocket-64k | 84,992 | 159,955 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,477 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,483 | 64,615 | 0.5182× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,381 | 26,652 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,780 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,302 | 87,718 | 0.9611× | 0.96× | ✅ |
| dns | 231,506 | 233,510 | 0.9914× | 0.99× | ✅ |
| file | 103,940 | 129,526 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8454×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
