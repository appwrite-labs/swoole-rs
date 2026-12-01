# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7a57d5e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,017 | 15,792 | 0.8876× | 0.89× | ✅ |
| echo-1k | 17,075 | 18,762 | 0.9101× | 0.91× | ✅ |
| json | 22,334 | 23,703 | 0.9422× | 0.95× | ✅ |
| service-health | 16,620 | 18,353 | 0.9056× | 0.91× | ✅ |
| websocket | 6,981 | 8,502 | 0.8211× | 0.81× | ✅ |
| timer | 205,998 | 328,346 | 0.6274× | 0.63× | ✅ |
| app | 131,024 | 141,735 | 0.9244× | 0.92× | ✅ |
| http2 | 19,949 | 21,365 | 0.9337× | 0.92× | ✅ |
| table | 224,175 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,216 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,111 | 33,571 | 0.9863× | 0.98× | ✅ |
| mysql | 50,914 | 52,381 | 0.9720× | 0.97× | ✅ |
| http-client | 35,573 | 37,709 | 0.9434× | 0.93× | ✅ |
| gzip | 194,577 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,102 | 181,777 | 0.9908× | 0.99× | ✅ |
| tcp-length | 4,813 | 4,945 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,285 | 10,388 | 0.5088× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9511× | 0.95× | ✅ |
| connect | 18,428 | 20,536 | 0.8974× | 0.89× | ✅ |
| https | 106,886 | 109,308 | 0.9778× | 0.98× | ✅ |
| wss | 102,088 | 105,220 | 0.9702× | 0.97× | ✅ |
| atomic | 51,130 | 51,709 | 0.9888× | 0.98× | ✅ |
| process-mode | 15,998 | 17,793 | 0.8991× | 0.89× | ✅ |
| http2-concurrent | 358,286 | 419,413 | 0.8543× | 0.85× | ✅ |
| websocket-64k | 90,274 | 159,938 | 0.5644× | 0.57× | ✅ |
| websocket-fragmented | 11,350 | 17,331 | 0.6549× | 0.65× | ✅ |
| upload | 417,603 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,344 | 64,795 | 0.5146× | 0.52× | ✅ |
| client | 19,018 | 20,469 | 0.9291× | 0.93× | ✅ |
| socket | 20,226 | 21,776 | 0.9288× | 0.93× | ✅ |
| pgsql | 23,309 | 25,379 | 0.9184× | 0.92× | ✅ |
| sqlite | 23,944 | 25,929 | 0.9235× | 0.92× | ✅ |
| curl | 84,280 | 88,007 | 0.9576× | 0.96× | ✅ |
| dns | 231,037 | 234,175 | 0.9866× | 0.99× | ✅ |
| file | 111,803 | 140,055 | 0.7983× | 0.79× | ✅ |

Geometric mean 0.8413×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
