# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ee70b65` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,615 | 0.9406× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,274 | 274,504 | 0.7514× | 0.75185× | ✅ |
| app | 130,240 | 139,590 | 0.9330× | 0.92× | ✅ |
| http2 | 19,299 | 21,459 | 0.8993× | 0.92× | ✅ |
| table | 223,481 | 245,931 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,856 | 51,617 | 0.9853× | 0.97× | ✅ |
| http-client | 34,701 | 37,448 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,164 | 0.9477× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,150 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 363,382 | 426,768 | 0.8515× | 0.85× | ✅ |
| websocket-64k | 84,993 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,477 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,490 | 64,622 | 0.5182× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,221 | 21,497 | 0.9406× | 0.93× | ✅ |
| pgsql | 23,383 | 26,650 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,780 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,381 | 87,721 | 0.9619× | 0.96× | ✅ |
| dns | 231,594 | 234,159 | 0.9890× | 0.99× | ✅ |
| file | 103,941 | 129,526 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8454×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
