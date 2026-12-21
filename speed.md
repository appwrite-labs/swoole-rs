# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ee70b65` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8291× | 0.82× | ✅ |
| timer | 206,346 | 274,538 | 0.7516× | 0.75185× | ✅ |
| app | 130,167 | 139,590 | 0.9325× | 0.92× | ✅ |
| http2 | 19,305 | 21,463 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,934 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,849 | 51,617 | 0.9851× | 0.97× | ✅ |
| http-client | 34,706 | 37,452 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,148 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,013 | 16,804 | 0.9529× | 0.94295× | ✅ |
| http2-concurrent | 362,673 | 426,767 | 0.8498× | 0.85× | ✅ |
| websocket-64k | 84,992 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6608× | 0.67314× | ✅ |
| upload | 417,463 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,512 | 64,644 | 0.5184× | 0.52× | ✅ |
| client | 19,016 | 20,190 | 0.9419× | 0.93× | ✅ |
| socket | 20,221 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,382 | 26,637 | 0.8778× | 0.92× | ✅ |
| sqlite | 23,781 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,224 | 87,662 | 0.9608× | 0.96× | ✅ |
| dns | 231,870 | 233,647 | 0.9924× | 0.99× | ✅ |
| file | 103,925 | 129,516 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
