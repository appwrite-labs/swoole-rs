# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `321fb6c` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,018 | 15,796 | 0.8875× | 0.89× | ✅ |
| echo-1k | 17,080 | 18,759 | 0.9105× | 0.91× | ✅ |
| json | 22,343 | 23,703 | 0.9426× | 0.95× | ✅ |
| service-health | 16,629 | 18,353 | 0.9061× | 0.91× | ✅ |
| websocket | 6,997 | 8,495 | 0.8237× | 0.81× | ✅ |
| timer | 205,943 | 328,299 | 0.6273× | 0.63× | ✅ |
| app | 130,577 | 141,677 | 0.9216× | 0.92× | ✅ |
| http2 | 19,970 | 21,366 | 0.9347× | 0.92× | ✅ |
| table | 224,181 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,222 | 101,626 | 0.9075× | 0.9× | ✅ |
| task | 33,129 | 33,574 | 0.9867× | 0.98× | ✅ |
| mysql | 50,915 | 52,382 | 0.9720× | 0.97× | ✅ |
| http-client | 35,581 | 37,706 | 0.9437× | 0.93× | ✅ |
| gzip | 194,577 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,115 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,945 | 0.9738× | 0.96× | ✅ |
| tcp-eof | 5,287 | 10,385 | 0.5091× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9512× | 0.95× | ✅ |
| connect | 18,656 | 20,601 | 0.9056× | 0.89× | ✅ |
| https | 106,890 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,108 | 105,233 | 0.9703× | 0.97× | ✅ |
| atomic | 51,143 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,041 | 17,838 | 0.8993× | 0.89× | ✅ |
| http2-concurrent | 360,890 | 422,451 | 0.8543× | 0.85× | ✅ |
| websocket-64k | 90,332 | 160,003 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,422 | 17,410 | 0.6561× | 0.65× | ✅ |
| upload | 417,641 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,429 | 64,834 | 0.5156× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,239 | 21,776 | 0.9294× | 0.93× | ✅ |
| pgsql | 23,315 | 25,379 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,889 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,281 | 88,012 | 0.9576× | 0.96× | ✅ |
| dns | 231,231 | 234,776 | 0.9849× | 0.99× | ✅ |
| file | 110,118 | 140,056 | 0.7862× | 0.79× | ✅ |

Geometric mean 0.8412×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
