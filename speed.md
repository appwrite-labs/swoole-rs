# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8291× | 0.82× | ✅ |
| timer | 206,347 | 274,631 | 0.7514× | 0.75185× | ✅ |
| app | 130,165 | 139,613 | 0.9323× | 0.92× | ✅ |
| http2 | 19,298 | 21,459 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,934 | 0.9066× | 0.91× | ✅ |
| channel | 93,052 | 101,713 | 0.9149× | 0.9× | ✅ |
| task | 32,994 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,856 | 51,617 | 0.9853× | 0.97× | ✅ |
| http-client | 34,699 | 37,450 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,164 | 0.9477× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,072 | 0.9793× | 0.98× | ✅ |
| wss | 102,153 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,013 | 16,804 | 0.9529× | 0.94295× | ✅ |
| http2-concurrent | 362,788 | 426,768 | 0.8501× | 0.85× | ✅ |
| websocket-64k | 84,987 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,765 | 0.6610× | 0.67314× | ✅ |
| upload | 417,459 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,490 | 64,622 | 0.5182× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,382 | 26,637 | 0.8778× | 0.92× | ✅ |
| sqlite | 23,781 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,253 | 87,781 | 0.9598× | 0.96× | ✅ |
| dns | 230,691 | 233,744 | 0.9869× | 0.99× | ✅ |
| file | 103,923 | 129,516 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
