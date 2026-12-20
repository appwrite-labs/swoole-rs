# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,580 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,035 | 8,490 | 0.8287× | 0.82× | ✅ |
| timer | 206,314 | 274,586 | 0.7514× | 0.75185× | ✅ |
| app | 130,204 | 139,537 | 0.9331× | 0.92× | ✅ |
| http2 | 19,296 | 21,463 | 0.8990× | 0.92× | ✅ |
| table | 222,969 | 245,934 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,345 | 0.9895× | 0.98× | ✅ |
| mysql | 50,860 | 51,614 | 0.9854× | 0.97× | ✅ |
| http-client | 34,700 | 37,445 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,823 | 109,076 | 0.9793× | 0.98× | ✅ |
| wss | 102,148 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,016 | 16,792 | 0.9538× | 0.94295× | ✅ |
| http2-concurrent | 363,711 | 426,575 | 0.8526× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,390 | 0.3312× | 0.34× | ✅ |
| static | 33,482 | 64,622 | 0.5181× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,216 | 21,497 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,385 | 26,655 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,785 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,393 | 87,658 | 0.9628× | 0.96× | ✅ |
| dns | 231,076 | 233,346 | 0.9903× | 0.99× | ✅ |
| file | 103,928 | 129,526 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8454×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
