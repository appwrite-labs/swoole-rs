# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,499 | 0.8258× | 0.82× | ✅ |
| timer | 205,970 | 328,280 | 0.6274× | 0.63× | ✅ |
| app | 130,608 | 141,791 | 0.9211× | 0.92× | ✅ |
| http2 | 19,947 | 21,365 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,570 | 0.9871× | 0.98× | ✅ |
| mysql | 50,919 | 52,381 | 0.9721× | 0.97× | ✅ |
| http-client | 35,582 | 37,707 | 0.9436× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,946 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,597 | 0.9024× | 0.89× | ✅ |
| https | 106,905 | 109,362 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,239 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,839 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 360,749 | 422,463 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,958 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,662 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,382 | 64,892 | 0.5144× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,317 | 25,375 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 87,983 | 0.9589× | 0.96× | ✅ |
| dns | 231,363 | 234,664 | 0.9859× | 0.99× | ✅ |
| file | 110,153 | 140,055 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
