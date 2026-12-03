# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `33cf2a7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,795 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8262× | 0.82× | ✅ |
| timer | 205,990 | 328,330 | 0.6274× | 0.63× | ✅ |
| app | 130,635 | 141,719 | 0.9218× | 0.92× | ✅ |
| http2 | 19,945 | 21,366 | 0.9335× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,053 | 33,465 | 0.9877× | 0.98× | ✅ |
| mysql | 50,851 | 52,164 | 0.9748× | 0.97× | ✅ |
| http-client | 35,615 | 37,696 | 0.9448× | 0.93× | ✅ |
| gzip | 194,470 | 197,420 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,147 | 181,596 | 0.9920× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,907 | 109,370 | 0.9775× | 0.98× | ✅ |
| wss | 102,126 | 105,239 | 0.9704× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,047 | 17,832 | 0.8999× | 0.89× | ✅ |
| http2-concurrent | 360,755 | 422,465 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,959 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,413 | 0.6552× | 0.65× | ✅ |
| upload | 417,662 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,382 | 64,921 | 0.5142× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,319 | 25,380 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 88,010 | 0.9586× | 0.96× | ✅ |
| dns | 231,036 | 234,713 | 0.9843× | 0.99× | ✅ |
| file | 110,155 | 140,056 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
