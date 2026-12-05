# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,347 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,018 | 8,499 | 0.8258× | 0.82× | ✅ |
| timer | 206,006 | 328,336 | 0.6274× | 0.63× | ✅ |
| app | 130,628 | 141,668 | 0.9221× | 0.92× | ✅ |
| http2 | 19,950 | 21,364 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,139 | 33,571 | 0.9871× | 0.98× | ✅ |
| mysql | 50,923 | 52,381 | 0.9722× | 0.97× | ✅ |
| http-client | 35,575 | 37,706 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,742 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,583 | 20,601 | 0.9020× | 0.89× | ✅ |
| https | 106,896 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,233 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,050 | 17,835 | 0.8999× | 0.89× | ✅ |
| http2-concurrent | 360,701 | 422,450 | 0.8538× | 0.85× | ✅ |
| websocket-64k | 84,960 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,648 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,411 | 64,921 | 0.5146× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,230 | 21,775 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,317 | 25,379 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,370 | 87,831 | 0.9606× | 0.96× | ✅ |
| dns | 231,125 | 234,128 | 0.9872× | 0.99× | ✅ |
| file | 110,155 | 140,056 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
