# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `e28f462` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,016 | 15,796 | 0.8873× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,762 | 0.9099× | 0.91× | ✅ |
| json | 22,334 | 23,703 | 0.9423× | 0.95× | ✅ |
| service-health | 16,620 | 18,353 | 0.9056× | 0.91× | ✅ |
| websocket | 6,981 | 8,498 | 0.8214× | 0.81× | ✅ |
| timer | 206,014 | 328,326 | 0.6275× | 0.63× | ✅ |
| app | 131,012 | 141,696 | 0.9246× | 0.92× | ✅ |
| http2 | 19,962 | 21,366 | 0.9343× | 0.92× | ✅ |
| table | 224,175 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,216 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,111 | 33,571 | 0.9863× | 0.98× | ✅ |
| mysql | 50,914 | 52,381 | 0.9720× | 0.97× | ✅ |
| http-client | 35,576 | 37,709 | 0.9434× | 0.93× | ✅ |
| gzip | 194,577 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,102 | 181,777 | 0.9908× | 0.99× | ✅ |
| tcp-length | 4,813 | 4,945 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,285 | 10,388 | 0.5088× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9512× | 0.95× | ✅ |
| connect | 18,465 | 20,601 | 0.8963× | 0.89× | ✅ |
| https | 106,918 | 109,370 | 0.9776× | 0.98× | ✅ |
| wss | 102,111 | 105,243 | 0.9702× | 0.97× | ✅ |
| atomic | 51,134 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,021 | 17,839 | 0.8981× | 0.89× | ✅ |
| http2-concurrent | 360,614 | 422,451 | 0.8536× | 0.85× | ✅ |
| websocket-64k | 90,316 | 160,004 | 0.5645× | 0.57× | ✅ |
| websocket-fragmented | 11,405 | 17,413 | 0.6550× | 0.65× | ✅ |
| upload | 417,628 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,378 | 64,816 | 0.5150× | 0.52× | ✅ |
| client | 19,020 | 20,469 | 0.9292× | 0.93× | ✅ |
| socket | 20,228 | 21,775 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,307 | 25,376 | 0.9185× | 0.92× | ✅ |
| sqlite | 23,948 | 25,929 | 0.9236× | 0.92× | ✅ |
| curl | 84,280 | 88,007 | 0.9577× | 0.96× | ✅ |
| dns | 231,082 | 234,517 | 0.9854× | 0.99× | ✅ |
| file | 111,803 | 140,059 | 0.7983× | 0.79× | ✅ |

Geometric mean 0.8412×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
