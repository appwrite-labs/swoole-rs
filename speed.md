# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `1d5ca3e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,017 | 15,792 | 0.8876× | 0.89× | ✅ |
| echo-1k | 17,075 | 18,758 | 0.9102× | 0.91× | ✅ |
| json | 22,337 | 23,699 | 0.9425× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 6,985 | 8,495 | 0.8222× | 0.81× | ✅ |
| timer | 205,996 | 328,381 | 0.6273× | 0.63× | ✅ |
| app | 131,017 | 141,643 | 0.9250× | 0.92× | ✅ |
| http2 | 19,971 | 21,369 | 0.9346× | 0.92× | ✅ |
| table | 224,175 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,216 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,107 | 33,574 | 0.9861× | 0.98× | ✅ |
| mysql | 50,910 | 52,385 | 0.9718× | 0.97× | ✅ |
| http-client | 35,576 | 37,703 | 0.9436× | 0.93× | ✅ |
| gzip | 194,573 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,102 | 181,777 | 0.9908× | 0.99× | ✅ |
| tcp-length | 4,813 | 4,945 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,285 | 10,388 | 0.5088× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9513× | 0.95× | ✅ |
| connect | 18,428 | 20,536 | 0.8974× | 0.89× | ✅ |
| https | 106,886 | 109,316 | 0.9778× | 0.98× | ✅ |
| wss | 102,091 | 105,216 | 0.9703× | 0.97× | ✅ |
| atomic | 51,130 | 51,709 | 0.9888× | 0.98× | ✅ |
| process-mode | 15,994 | 17,796 | 0.8987× | 0.89× | ✅ |
| http2-concurrent | 358,272 | 419,413 | 0.8542× | 0.85× | ✅ |
| websocket-64k | 90,274 | 159,938 | 0.5644× | 0.57× | ✅ |
| websocket-fragmented | 11,351 | 17,334 | 0.6548× | 0.65× | ✅ |
| upload | 417,602 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,344 | 64,795 | 0.5146× | 0.52× | ✅ |
| client | 19,017 | 20,469 | 0.9291× | 0.93× | ✅ |
| socket | 20,226 | 21,775 | 0.9289× | 0.93× | ✅ |
| pgsql | 23,309 | 25,376 | 0.9185× | 0.92× | ✅ |
| sqlite | 23,948 | 25,929 | 0.9236× | 0.92× | ✅ |
| curl | 84,276 | 87,990 | 0.9578× | 0.96× | ✅ |
| dns | 231,237 | 234,734 | 0.9851× | 0.99× | ✅ |
| file | 111,804 | 139,686 | 0.8004× | 0.79× | ✅ |

Geometric mean 0.8414×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
