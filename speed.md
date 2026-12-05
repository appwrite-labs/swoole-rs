# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,741 | 0.8896× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,707 | 0.9125× | 0.91× | ✅ |
| json | 22,332 | 23,648 | 0.9443× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 6,998 | 8,479 | 0.8254× | 0.82× | ✅ |
| timer | 206,044 | 328,199 | 0.6278× | 0.63× | ✅ |
| app | 130,582 | 141,710 | 0.9215× | 0.92× | ✅ |
| http2 | 19,955 | 21,369 | 0.9338× | 0.92× | ✅ |
| table | 224,627 | 247,606 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,052 | 33,464 | 0.9877× | 0.98× | ✅ |
| mysql | 50,847 | 52,158 | 0.9749× | 0.97× | ✅ |
| http-client | 35,603 | 37,697 | 0.9444× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,151 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,114 | 0.9512× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,706 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,050 | 17,842 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 360,661 | 422,451 | 0.8537× | 0.85× | ✅ |
| websocket-64k | 84,961 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,413 | 0.6551× | 0.65× | ✅ |
| upload | 417,659 | 1,260,752 | 0.3313× | 0.34× | ✅ |
| static | 33,404 | 64,914 | 0.5146× | 0.52× | ✅ |
| client | 19,032 | 20,469 | 0.9298× | 0.93× | ✅ |
| socket | 20,233 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,377 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,369 | 88,009 | 0.9586× | 0.96× | ✅ |
| dns | 231,180 | 234,641 | 0.9852× | 0.99× | ✅ |
| file | 110,159 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
