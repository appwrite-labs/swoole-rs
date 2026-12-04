# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,758 | 0.9113× | 0.91× | ✅ |
| json | 22,348 | 23,699 | 0.9430× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 7,022 | 8,495 | 0.8266× | 0.82× | ✅ |
| timer | 206,014 | 328,676 | 0.6268× | 0.63× | ✅ |
| app | 130,581 | 141,726 | 0.9214× | 0.92× | ✅ |
| http2 | 19,946 | 21,365 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,056 | 33,464 | 0.9878× | 0.98× | ✅ |
| mysql | 50,851 | 52,149 | 0.9751× | 0.97× | ✅ |
| http-client | 35,615 | 37,700 | 0.9447× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,114 | 0.9512× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,051 | 17,838 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,710 | 422,454 | 0.8538× | 0.85× | ✅ |
| websocket-64k | 84,964 | 160,004 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,413 | 0.6551× | 0.65× | ✅ |
| upload | 417,659 | 1,260,752 | 0.3313× | 0.34× | ✅ |
| static | 33,394 | 64,921 | 0.5144× | 0.52× | ✅ |
| client | 19,026 | 20,465 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,378 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,624 | 87,792 | 0.9639× | 0.96× | ✅ |
| dns | 231,589 | 234,738 | 0.9866× | 0.99× | ✅ |
| file | 110,147 | 140,059 | 0.7864× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
