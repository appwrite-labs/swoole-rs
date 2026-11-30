# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `2d3382f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,970 | 15,792 | 0.8846× | 0.89× | ✅ |
| echo-1k | 17,028 | 18,762 | 0.9076× | 0.91× | ✅ |
| json | 22,289 | 23,703 | 0.9403× | 0.95× | ✅ |
| service-health | 16,567 | 18,353 | 0.9027× | 0.91× | ✅ |
| websocket | 6,911 | 8,495 | 0.8135× | 0.81× | ✅ |
| timer | 205,876 | 328,383 | 0.6269× | 0.63× | ✅ |
| app | 130,552 | 141,414 | 0.9232× | 0.92× | ✅ |
| http2 | 19,875 | 21,366 | 0.9302× | 0.92× | ✅ |
| table | 222,586 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,163 | 101,626 | 0.9069× | 0.9× | ✅ |
| task | 33,062 | 33,567 | 0.9850× | 0.98× | ✅ |
| mysql | 50,821 | 52,381 | 0.9702× | 0.97× | ✅ |
| http-client | 35,508 | 37,706 | 0.9417× | 0.93× | ✅ |
| gzip | 194,526 | 197,665 | 0.9841× | 0.99× | ✅ |
| websocket-deflate | 180,108 | 181,777 | 0.9908× | 0.99× | ✅ |
| tcp-length | 4,829 | 4,945 | 0.9766× | 0.96× | ✅ |
| tcp-eof | 5,282 | 10,388 | 0.5085× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9512× | 0.95× | ✅ |
| connect | 18,290 | 20,536 | 0.8906× | 0.89× | ✅ |
| https | 106,744 | 109,316 | 0.9765× | 0.98× | ✅ |
| wss | 101,961 | 105,210 | 0.9691× | 0.97× | ✅ |
| atomic | 51,085 | 51,709 | 0.9879× | 0.98× | ✅ |
| process-mode | 15,905 | 17,792 | 0.8939× | 0.89× | ✅ |
| http2-concurrent | 356,374 | 419,409 | 0.8497× | 0.85× | ✅ |
| websocket-64k | 90,210 | 159,942 | 0.5640× | 0.57× | ✅ |
| websocket-fragmented | 11,259 | 17,331 | 0.6496× | 0.65× | ✅ |
| upload | 417,145 | 1,260,676 | 0.3309× | 0.34× | ✅ |
| static | 33,293 | 64,783 | 0.5139× | 0.52× | ✅ |
| client | 18,947 | 20,469 | 0.9257× | 0.93× | ✅ |
| socket | 20,152 | 21,775 | 0.9255× | 0.93× | ✅ |
| pgsql | 23,261 | 25,378 | 0.9166× | 0.92× | ✅ |
| sqlite | 23,850 | 25,929 | 0.9198× | 0.92× | ✅ |
| curl | 84,379 | 88,008 | 0.9588× | 0.97× | ✅ |
| dns | 231,423 | 234,786 | 0.9857× | 0.99× | ✅ |
| file | 110,550 | 140,059 | 0.7893× | 0.79× | ✅ |

Geometric mean 0.8390×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
