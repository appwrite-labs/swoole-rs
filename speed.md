# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,759 | 0.9112× | 0.91× | ✅ |
| json | 22,348 | 23,699 | 0.9430× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,022 | 8,499 | 0.8263× | 0.82× | ✅ |
| timer | 205,990 | 328,343 | 0.6274× | 0.63× | ✅ |
| app | 130,596 | 141,670 | 0.9218× | 0.92× | ✅ |
| http2 | 19,940 | 21,369 | 0.9331× | 0.92× | ✅ |
| table | 224,179 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,223 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,570 | 0.9871× | 0.98× | ✅ |
| mysql | 50,920 | 52,381 | 0.9721× | 0.97× | ✅ |
| http-client | 35,576 | 37,710 | 0.9434× | 0.93× | ✅ |
| gzip | 194,591 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,362 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,842 | 0.8994× | 0.89× | ✅ |
| http2-concurrent | 360,697 | 422,454 | 0.8538× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,413 | 0.6553× | 0.65× | ✅ |
| upload | 417,658 | 1,260,752 | 0.3313× | 0.34× | ✅ |
| static | 33,304 | 64,809 | 0.5139× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,229 | 21,776 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,317 | 25,376 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,365 | 87,661 | 0.9624× | 0.96× | ✅ |
| dns | 231,124 | 234,458 | 0.9858× | 0.99× | ✅ |
| file | 110,159 | 139,970 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
