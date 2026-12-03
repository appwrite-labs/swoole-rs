# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `33cf2a7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,347 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,022 | 8,502 | 0.8259× | 0.82× | ✅ |
| timer | 205,993 | 328,314 | 0.6274× | 0.63× | ✅ |
| app | 130,574 | 141,683 | 0.9216× | 0.92× | ✅ |
| http2 | 19,941 | 21,370 | 0.9332× | 0.92× | ✅ |
| table | 224,179 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,223 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,056 | 33,461 | 0.9879× | 0.98× | ✅ |
| mysql | 50,847 | 52,168 | 0.9747× | 0.97× | ✅ |
| http-client | 35,617 | 37,698 | 0.9448× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,592 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,923 | 0.9739× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,706 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,051 | 17,832 | 0.9001× | 0.89× | ✅ |
| http2-concurrent | 360,735 | 422,451 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,413 | 0.6550× | 0.65× | ✅ |
| upload | 417,645 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,433 | 64,943 | 0.5148× | 0.52× | ✅ |
| client | 19,026 | 20,469 | 0.9295× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,376 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 87,835 | 0.9605× | 0.96× | ✅ |
| dns | 231,580 | 234,415 | 0.9879× | 0.99× | ✅ |
| file | 110,147 | 139,966 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
