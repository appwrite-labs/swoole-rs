# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a700aa3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,574 | 18,372 | 0.9021× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8291× | 0.82× | ✅ |
| timer | 206,284 | 274,623 | 0.7512× | 0.75185× | ✅ |
| app | 130,106 | 139,534 | 0.9324× | 0.92× | ✅ |
| http2 | 19,302 | 21,461 | 0.8994× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,993 | 33,360 | 0.9890× | 0.98× | ✅ |
| mysql | 50,857 | 51,606 | 0.9855× | 0.97× | ✅ |
| http-client | 34,753 | 37,446 | 0.9281× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,158 | 105,059 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 363,399 | 426,763 | 0.8515× | 0.85× | ✅ |
| websocket-64k | 84,994 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,784 | 0.6599× | 0.67314× | ✅ |
| upload | 417,468 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,329 | 64,469 | 0.5170× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,379 | 26,650 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,777 | 25,853 | 0.9197× | 0.92× | ✅ |
| curl | 84,210 | 87,703 | 0.9602× | 0.96× | ✅ |
| dns | 231,196 | 233,953 | 0.9882× | 0.99× | ✅ |
| file | 103,839 | 129,440 | 0.8022× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
