# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,741 | 0.8896× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,707 | 0.9125× | 0.91× | ✅ |
| json | 22,332 | 23,652 | 0.9442× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 6,995 | 8,479 | 0.8250× | 0.82× | ✅ |
| timer | 206,145 | 328,237 | 0.6280× | 0.63× | ✅ |
| app | 130,639 | 141,740 | 0.9217× | 0.92× | ✅ |
| http2 | 19,955 | 21,370 | 0.9338× | 0.92× | ✅ |
| table | 224,623 | 247,606 | 0.9072× | 0.91× | ✅ |
| channel | 92,223 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,139 | 33,570 | 0.9871× | 0.98× | ✅ |
| mysql | 50,924 | 52,382 | 0.9722× | 0.97× | ✅ |
| http-client | 35,578 | 37,706 | 0.9436× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,583 | 20,601 | 0.9020× | 0.89× | ✅ |
| https | 106,901 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,706 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,047 | 17,832 | 0.8999× | 0.89× | ✅ |
| http2-concurrent | 360,751 | 422,452 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,413 | 0.6552× | 0.65× | ✅ |
| upload | 417,659 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,382 | 64,892 | 0.5144× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9296× | 0.93× | ✅ |
| socket | 20,229 | 21,775 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,317 | 25,377 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,366 | 87,965 | 0.9591× | 0.96× | ✅ |
| dns | 231,179 | 234,636 | 0.9853× | 0.99× | ✅ |
| file | 110,153 | 139,967 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
