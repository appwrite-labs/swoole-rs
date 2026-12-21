# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ea370b1` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,578 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,252 | 274,592 | 0.7511× | 0.75185× | ✅ |
| app | 130,172 | 139,570 | 0.9327× | 0.92× | ✅ |
| http2 | 19,304 | 21,464 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,934 | 0.9066× | 0.91× | ✅ |
| channel | 93,052 | 101,713 | 0.9149× | 0.9× | ✅ |
| task | 32,999 | 33,346 | 0.9896× | 0.98× | ✅ |
| mysql | 50,860 | 51,613 | 0.9854× | 0.97× | ✅ |
| http-client | 34,706 | 37,456 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,409 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 363,504 | 426,768 | 0.8518× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,081 | 16,768 | 0.6608× | 0.67314× | ✅ |
| upload | 417,481 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,537 | 64,669 | 0.5186× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,218 | 21,496 | 0.9405× | 0.93× | ✅ |
| pgsql | 23,378 | 26,651 | 0.8772× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9196× | 0.92× | ✅ |
| curl | 84,385 | 87,718 | 0.9620× | 0.96× | ✅ |
| dns | 231,663 | 233,736 | 0.9911× | 0.99× | ✅ |
| file | 103,926 | 129,529 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8454×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
