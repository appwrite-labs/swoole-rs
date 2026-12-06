# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,796 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 7,018 | 8,502 | 0.8255× | 0.82× | ✅ |
| timer | 206,086 | 328,303 | 0.6277× | 0.63× | ✅ |
| app | 130,633 | 141,650 | 0.9222× | 0.92× | ✅ |
| http2 | 19,955 | 21,369 | 0.9338× | 0.92× | ✅ |
| table | 224,182 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,053 | 33,464 | 0.9877× | 0.98× | ✅ |
| mysql | 50,846 | 52,164 | 0.9747× | 0.97× | ✅ |
| http-client | 35,603 | 37,701 | 0.9443× | 0.93× | ✅ |
| gzip | 194,473 | 197,424 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,151 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,925 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,549 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,873 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,106 | 105,220 | 0.9704× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,028 | 17,776 | 0.9017× | 0.89× | ✅ |
| http2-concurrent | 358,381 | 419,417 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,924 | 159,938 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,334 | 0.6551× | 0.65× | ✅ |
| upload | 417,608 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,310 | 64,820 | 0.5139× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,772 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,318 | 25,379 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 87,835 | 0.9605× | 0.96× | ✅ |
| dns | 231,176 | 234,421 | 0.9862× | 0.99× | ✅ |
| file | 110,157 | 140,056 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
