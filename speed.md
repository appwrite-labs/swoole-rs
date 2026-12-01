# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d8e5bb8` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,955 | 15,745 | 0.8863× | 0.89× | ✅ |
| echo-1k | 17,012 | 18,708 | 0.9094× | 0.91× | ✅ |
| json | 22,279 | 23,648 | 0.9421× | 0.95× | ✅ |
| service-health | 16,581 | 18,349 | 0.9037× | 0.91× | ✅ |
| websocket | 6,906 | 8,475 | 0.8148× | 0.81× | ✅ |
| timer | 205,966 | 328,257 | 0.6275× | 0.63× | ✅ |
| app | 130,564 | 141,683 | 0.9215× | 0.92× | ✅ |
| http2 | 19,978 | 21,369 | 0.9349× | 0.92× | ✅ |
| table | 223,109 | 247,602 | 0.9011× | 0.91× | ✅ |
| channel | 92,174 | 101,630 | 0.9070× | 0.9× | ✅ |
| task | 33,077 | 33,571 | 0.9853× | 0.98× | ✅ |
| mysql | 50,825 | 52,381 | 0.9703× | 0.97× | ✅ |
| http-client | 35,520 | 37,709 | 0.9419× | 0.93× | ✅ |
| gzip | 194,538 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,121 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9517× | 0.95× | ✅ |
| connect | 18,332 | 20,536 | 0.8927× | 0.89× | ✅ |
| https | 106,767 | 109,319 | 0.9767× | 0.98× | ✅ |
| wss | 101,984 | 105,216 | 0.9693× | 0.97× | ✅ |
| atomic | 51,092 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,923 | 17,792 | 0.8950× | 0.89× | ✅ |
| http2-concurrent | 361,243 | 419,413 | 0.8613× | 0.85× | ✅ |
| websocket-64k | 90,227 | 159,938 | 0.5641× | 0.57× | ✅ |
| websocket-fragmented | 11,287 | 17,334 | 0.6511× | 0.65× | ✅ |
| upload | 417,197 | 1,260,680 | 0.3309× | 0.34× | ✅ |
| static | 33,449 | 64,907 | 0.5153× | 0.52× | ✅ |
| client | 18,958 | 20,469 | 0.9262× | 0.93× | ✅ |
| socket | 20,167 | 21,776 | 0.9261× | 0.93× | ✅ |
| pgsql | 23,270 | 25,380 | 0.9169× | 0.92× | ✅ |
| sqlite | 23,861 | 25,929 | 0.9203× | 0.92× | ✅ |
| curl | 84,388 | 88,013 | 0.9588× | 0.96× | ✅ |
| dns | 231,085 | 234,767 | 0.9843× | 0.99× | ✅ |
| file | 110,561 | 140,055 | 0.7894× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
