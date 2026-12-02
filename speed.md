# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `f9d31d5` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,018 | 15,796 | 0.8875× | 0.89× | ✅ |
| echo-1k | 17,080 | 18,762 | 0.9104× | 0.91× | ✅ |
| json | 22,343 | 23,703 | 0.9426× | 0.95× | ✅ |
| service-health | 16,625 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 6,997 | 8,498 | 0.8234× | 0.81× | ✅ |
| timer | 205,947 | 328,389 | 0.6271× | 0.63× | ✅ |
| app | 130,579 | 141,439 | 0.9232× | 0.92× | ✅ |
| http2 | 19,970 | 21,365 | 0.9347× | 0.92× | ✅ |
| table | 224,181 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,222 | 101,626 | 0.9075× | 0.9× | ✅ |
| task | 33,128 | 33,574 | 0.9867× | 0.98× | ✅ |
| mysql | 50,915 | 52,382 | 0.9720× | 0.97× | ✅ |
| http-client | 35,580 | 37,706 | 0.9436× | 0.93× | ✅ |
| gzip | 194,577 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,118 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,945 | 0.9738× | 0.96× | ✅ |
| tcp-eof | 5,287 | 10,388 | 0.5090× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9511× | 0.95× | ✅ |
| connect | 18,659 | 20,601 | 0.9058× | 0.89× | ✅ |
| https | 106,895 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,105 | 105,243 | 0.9702× | 0.97× | ✅ |
| atomic | 51,143 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,041 | 17,839 | 0.8992× | 0.89× | ✅ |
| http2-concurrent | 360,996 | 422,456 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 90,332 | 160,004 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,421 | 17,413 | 0.6559× | 0.65× | ✅ |
| upload | 417,639 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,429 | 64,863 | 0.5154× | 0.52× | ✅ |
| client | 19,030 | 20,466 | 0.9298× | 0.93× | ✅ |
| socket | 20,243 | 21,775 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,315 | 25,375 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,889 | 25,914 | 0.9219× | 0.92× | ✅ |
| curl | 84,281 | 87,835 | 0.9595× | 0.96× | ✅ |
| dns | 231,319 | 234,539 | 0.9863× | 0.99× | ✅ |
| file | 110,118 | 139,970 | 0.7867× | 0.79× | ✅ |

Geometric mean 0.8414×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
