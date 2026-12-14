# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,039 | 8,485 | 0.8296× | 0.82× | ✅ |
| timer | 206,411 | 274,898 | 0.7509× | 0.75185× | ✅ |
| app | 130,161 | 139,523 | 0.9329× | 0.92× | ✅ |
| http2 | 19,296 | 21,457 | 0.8993× | 0.92× | ✅ |
| table | 222,521 | 245,934 | 0.9048× | 0.91× | ✅ |
| channel | 93,052 | 101,713 | 0.9149× | 0.9× | ✅ |
| task | 32,995 | 33,350 | 0.9894× | 0.98× | ✅ |
| mysql | 50,860 | 51,618 | 0.9853× | 0.97× | ✅ |
| http-client | 34,710 | 37,450 | 0.9268× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,397 | 0.5014× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,799 | 0.9532× | 0.94295× | ✅ |
| http2-concurrent | 363,361 | 426,767 | 0.8514× | 0.85× | ✅ |
| websocket-64k | 84,999 | 159,967 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,781 | 0.6601× | 0.67314× | ✅ |
| upload | 417,468 | 1,260,397 | 0.3312× | 0.34× | ✅ |
| static | 33,275 | 64,415 | 0.5166× | 0.52× | ✅ |
| client | 19,012 | 20,189 | 0.9417× | 0.93× | ✅ |
| socket | 20,227 | 21,496 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,390 | 26,650 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,789 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,180 | 87,780 | 0.9590× | 0.96× | ✅ |
| dns | 231,769 | 233,882 | 0.9910× | 0.99× | ✅ |
| file | 103,845 | 129,439 | 0.8023× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
