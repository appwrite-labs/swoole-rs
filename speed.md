# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,213 | 23,606 | 0.9410× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,487 | 0.8296× | 0.82× | ✅ |
| timer | 206,261 | 274,525 | 0.7513× | 0.75185× | ✅ |
| app | 130,153 | 139,487 | 0.9331× | 0.92× | ✅ |
| http2 | 19,301 | 21,462 | 0.8993× | 0.92× | ✅ |
| table | 222,521 | 245,931 | 0.9048× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,346 | 0.9896× | 0.98× | ✅ |
| mysql | 50,856 | 51,618 | 0.9852× | 0.97× | ✅ |
| http-client | 34,705 | 37,450 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,398 | 0.5013× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,154 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 363,367 | 426,767 | 0.8514× | 0.85× | ✅ |
| websocket-64k | 84,988 | 159,968 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,781 | 0.6601× | 0.67314× | ✅ |
| upload | 417,459 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,282 | 64,422 | 0.5166× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,227 | 21,497 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,390 | 26,652 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,788 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,276 | 87,779 | 0.9601× | 0.96× | ✅ |
| dns | 231,555 | 233,470 | 0.9918× | 0.99× | ✅ |
| file | 103,867 | 129,445 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
