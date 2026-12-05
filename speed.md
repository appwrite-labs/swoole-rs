# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,758 | 0.9113× | 0.91× | ✅ |
| json | 22,348 | 23,699 | 0.9430× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,018 | 8,502 | 0.8254× | 0.82× | ✅ |
| timer | 206,031 | 328,316 | 0.6275× | 0.63× | ✅ |
| app | 130,578 | 141,397 | 0.9235× | 0.92× | ✅ |
| http2 | 19,950 | 21,365 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,139 | 33,570 | 0.9872× | 0.98× | ✅ |
| mysql | 50,928 | 52,381 | 0.9723× | 0.97× | ✅ |
| http-client | 35,578 | 37,709 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,742 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,546 | 20,536 | 0.9031× | 0.89× | ✅ |
| https | 106,878 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,219 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,024 | 17,777 | 0.9014× | 0.89× | ✅ |
| http2-concurrent | 358,491 | 419,421 | 0.8547× | 0.85× | ✅ |
| websocket-64k | 84,916 | 159,938 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,331 | 0.6555× | 0.65× | ✅ |
| upload | 417,611 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,368 | 64,907 | 0.5141× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,377 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,884 | 25,925 | 0.9213× | 0.92× | ✅ |
| curl | 84,370 | 87,832 | 0.9606× | 0.96× | ✅ |
| dns | 230,993 | 234,507 | 0.9850× | 0.99× | ✅ |
| file | 110,163 | 139,686 | 0.7886× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
