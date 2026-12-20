# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,035 | 8,486 | 0.8291× | 0.82× | ✅ |
| timer | 206,317 | 274,536 | 0.7515× | 0.75185× | ✅ |
| app | 130,127 | 139,606 | 0.9321× | 0.92× | ✅ |
| http2 | 19,296 | 21,463 | 0.8991× | 0.92× | ✅ |
| table | 222,969 | 245,934 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,360 | 0.9890× | 0.98× | ✅ |
| mysql | 50,856 | 51,608 | 0.9854× | 0.97× | ✅ |
| http-client | 34,701 | 37,452 | 0.9265× | 0.9355× | ✅ |
| gzip | 194,713 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,071 | 0.9794× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,801 | 0.9531× | 0.94295× | ✅ |
| http2-concurrent | 363,059 | 426,768 | 0.8507× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,769 | 0.6609× | 0.67314× | ✅ |
| upload | 417,470 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,512 | 64,644 | 0.5184× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,217 | 21,497 | 0.9405× | 0.93× | ✅ |
| pgsql | 23,391 | 26,648 | 0.8778× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,312 | 87,798 | 0.9603× | 0.96× | ✅ |
| dns | 231,526 | 233,767 | 0.9904× | 0.99× | ✅ |
| file | 103,936 | 129,526 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
