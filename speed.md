# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ee70b65` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,051 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,212 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,487 | 0.8296× | 0.82× | ✅ |
| timer | 206,339 | 274,631 | 0.7513× | 0.75185× | ✅ |
| app | 130,179 | 139,583 | 0.9326× | 0.92× | ✅ |
| http2 | 19,304 | 21,464 | 0.8994× | 0.92× | ✅ |
| table | 222,973 | 245,934 | 0.9066× | 0.91× | ✅ |
| channel | 93,052 | 101,713 | 0.9149× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,610 | 0.9855× | 0.97× | ✅ |
| http-client | 34,703 | 37,456 | 0.9265× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,012 | 16,801 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 363,191 | 426,767 | 0.8510× | 0.85× | ✅ |
| websocket-64k | 84,988 | 159,951 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6607× | 0.67314× | ✅ |
| upload | 417,481 | 1,260,400 | 0.3312× | 0.34× | ✅ |
| static | 33,508 | 64,640 | 0.5184× | 0.52× | ✅ |
| client | 19,019 | 20,189 | 0.9421× | 0.93× | ✅ |
| socket | 20,221 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,384 | 26,652 | 0.8774× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9197× | 0.92× | ✅ |
| curl | 84,371 | 87,799 | 0.9610× | 0.96× | ✅ |
| dns | 231,047 | 233,589 | 0.9891× | 0.99× | ✅ |
| file | 103,928 | 129,529 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
