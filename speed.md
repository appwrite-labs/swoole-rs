# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `1a19d36` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,989 | 15,792 | 0.8858× | 0.89× | ✅ |
| echo-1k | 17,046 | 18,758 | 0.9087× | 0.91× | ✅ |
| json | 22,309 | 23,699 | 0.9413× | 0.95× | ✅ |
| service-health | 16,588 | 18,349 | 0.9040× | 0.91× | ✅ |
| websocket | 6,930 | 8,495 | 0.8157× | 0.81× | ✅ |
| timer | 205,882 | 328,439 | 0.6269× | 0.63× | ✅ |
| app | 130,556 | 141,609 | 0.9219× | 0.92× | ✅ |
| http2 | 19,966 | 21,369 | 0.9343× | 0.92× | ✅ |
| table | 222,604 | 247,158 | 0.9007× | 0.91× | ✅ |
| channel | 92,185 | 101,630 | 0.9071× | 0.9× | ✅ |
| task | 33,076 | 33,570 | 0.9853× | 0.98× | ✅ |
| mysql | 50,834 | 52,385 | 0.9704× | 0.97× | ✅ |
| http-client | 35,534 | 37,707 | 0.9424× | 0.93× | ✅ |
| gzip | 194,557 | 197,661 | 0.9843× | 0.99× | ✅ |
| websocket-deflate | 180,131 | 181,773 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,385 | 0.5094× | 0.5× | ✅ |
| udp | 7,743 | 8,137 | 0.9516× | 0.95× | ✅ |
| connect | 18,367 | 20,601 | 0.8916× | 0.89× | ✅ |
| https | 106,812 | 109,370 | 0.9766× | 0.98× | ✅ |
| wss | 102,005 | 105,229 | 0.9694× | 0.97× | ✅ |
| atomic | 51,102 | 51,709 | 0.9883× | 0.98× | ✅ |
| process-mode | 15,953 | 17,838 | 0.8943× | 0.89× | ✅ |
| http2-concurrent | 363,816 | 422,452 | 0.8612× | 0.85× | ✅ |
| websocket-64k | 90,271 | 160,000 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,338 | 17,413 | 0.6511× | 0.65× | ✅ |
| upload | 417,617 | 1,260,750 | 0.3312× | 0.34× | ✅ |
| static | 33,289 | 64,816 | 0.5136× | 0.52× | ✅ |
| client | 18,965 | 20,469 | 0.9265× | 0.93× | ✅ |
| socket | 20,174 | 21,775 | 0.9265× | 0.93× | ✅ |
| pgsql | 23,281 | 25,380 | 0.9173× | 0.92× | ✅ |
| sqlite | 23,864 | 25,925 | 0.9205× | 0.92× | ✅ |
| curl | 84,480 | 88,009 | 0.9599× | 0.96× | ✅ |
| dns | 230,965 | 234,598 | 0.9845× | 0.99× | ✅ |
| file | 110,575 | 140,055 | 0.7895× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
