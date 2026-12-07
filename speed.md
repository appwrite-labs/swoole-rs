# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,000 | 15,745 | 0.8892× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,707 | 0.9125× | 0.91× | ✅ |
| json | 22,333 | 23,652 | 0.9442× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 6,999 | 8,475 | 0.8258× | 0.82× | ✅ |
| timer | 206,095 | 328,247 | 0.6279× | 0.63× | ✅ |
| app | 130,609 | 141,674 | 0.9219× | 0.92× | ✅ |
| http2 | 19,948 | 21,365 | 0.9337× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,056 | 33,468 | 0.9877× | 0.98× | ✅ |
| mysql | 50,845 | 52,164 | 0.9747× | 0.97× | ✅ |
| http-client | 35,619 | 37,698 | 0.9449× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,592 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,835 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,756 | 422,463 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,960 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,648 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,375 | 64,885 | 0.5144× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,317 | 25,377 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,369 | 88,009 | 0.9586× | 0.96× | ✅ |
| dns | 231,164 | 234,593 | 0.9854× | 0.99× | ✅ |
| file | 110,159 | 139,970 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
