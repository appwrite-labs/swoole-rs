# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `efda786` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,943 | 15,751 | 0.8852× | 0.89× | ✅ |
| echo-1k | 17,039 | 18,701 | 0.9111× | 0.91× | ✅ |
| json | 22,195 | 23,609 | 0.9401× | 0.95× | ✅ |
| service-health | 16,567 | 18,372 | 0.9017× | 0.91× | ✅ |
| websocket | 7,006 | 8,490 | 0.8252× | 0.82× | ✅ |
| timer | 206,306 | 274,490 | 0.7516× | 0.75185× | ✅ |
| app | 130,024 | 139,556 | 0.9317× | 0.92× | ✅ |
| http2 | 19,244 | 21,457 | 0.8968× | 0.92× | ✅ |
| table | 222,508 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 92,146 | 101,709 | 0.9060× | 0.9× | ✅ |
| task | 32,988 | 33,351 | 0.9891× | 0.98× | ✅ |
| mysql | 50,811 | 51,618 | 0.9844× | 0.97× | ✅ |
| http-client | 35,609 | 37,450 | 0.9509× | 0.9355× | ✅ |
| gzip | 194,699 | 197,584 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,054 | 181,507 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,968 | 0.9675× | 0.96× | ✅ |
| tcp-eof | 5,173 | 10,398 | 0.4975× | 0.5× | ✅ |
| udp | 7,730 | 8,163 | 0.9470× | 0.95× | ✅ |
| connect | 18,611 | 20,399 | 0.9124× | 0.89714× | ✅ |
| https | 106,810 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,128 | 105,046 | 0.9722× | 0.97× | ✅ |
| atomic | 51,069 | 51,698 | 0.9878× | 0.98× | ✅ |
| process-mode | 15,998 | 16,801 | 0.9522× | 0.94295× | ✅ |
| http2-concurrent | 363,741 | 426,767 | 0.8523× | 0.85× | ✅ |
| websocket-64k | 84,957 | 159,971 | 0.5311× | 0.54× | ✅ |
| websocket-fragmented | 11,014 | 16,781 | 0.6563× | 0.67314× | ✅ |
| upload | 417,474 | 1,260,393 | 0.3312× | 0.34× | ✅ |
| static | 33,413 | 64,556 | 0.5176× | 0.52× | ✅ |
| client | 18,985 | 20,190 | 0.9403× | 0.93× | ✅ |
| socket | 20,200 | 21,497 | 0.9397× | 0.93× | ✅ |
| pgsql | 23,356 | 26,643 | 0.8766× | 0.92× | ✅ |
| sqlite | 23,752 | 25,848 | 0.9189× | 0.92× | ✅ |
| curl | 84,315 | 87,638 | 0.9621× | 0.96× | ✅ |
| dns | 231,589 | 234,148 | 0.9891× | 0.99× | ✅ |
| file | 103,491 | 129,430 | 0.7996× | 0.79× | ✅ |

Geometric mean 0.8445×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
