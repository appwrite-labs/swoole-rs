# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,212 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,281 | 274,534 | 0.7514× | 0.75185× | ✅ |
| app | 130,170 | 139,535 | 0.9329× | 0.92× | ✅ |
| http2 | 19,294 | 21,462 | 0.8990× | 0.92× | ✅ |
| table | 222,516 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,995 | 33,351 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,618 | 0.9853× | 0.97× | ✅ |
| http-client | 34,705 | 37,446 | 0.9268× | 0.9355× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,397 | 0.5014× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,814 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,155 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,018 | 16,793 | 0.9538× | 0.94295× | ✅ |
| http2-concurrent | 362,965 | 426,576 | 0.8509× | 0.85× | ✅ |
| websocket-64k | 84,993 | 159,971 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,784 | 0.6602× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,380 | 64,520 | 0.5174× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9410× | 0.93× | ✅ |
| pgsql | 23,381 | 26,645 | 0.8775× | 0.92× | ✅ |
| sqlite | 23,779 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,521 | 87,729 | 0.9634× | 0.96× | ✅ |
| dns | 230,986 | 233,918 | 0.9875× | 0.99× | ✅ |
| file | 103,841 | 129,429 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
