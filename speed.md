# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d8e5bb8` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,959 | 15,745 | 0.8866× | 0.89× | ✅ |
| echo-1k | 17,012 | 18,711 | 0.9092× | 0.91× | ✅ |
| json | 22,276 | 23,652 | 0.9418× | 0.95× | ✅ |
| service-health | 16,578 | 18,353 | 0.9033× | 0.91× | ✅ |
| websocket | 6,903 | 8,475 | 0.8145× | 0.81× | ✅ |
| timer | 205,912 | 328,253 | 0.6273× | 0.63× | ✅ |
| app | 130,582 | 141,690 | 0.9216× | 0.92× | ✅ |
| http2 | 19,969 | 21,365 | 0.9347× | 0.92× | ✅ |
| table | 223,109 | 247,602 | 0.9011× | 0.91× | ✅ |
| channel | 92,174 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,076 | 33,571 | 0.9853× | 0.98× | ✅ |
| mysql | 50,817 | 52,385 | 0.9701× | 0.97× | ✅ |
| http-client | 35,519 | 37,710 | 0.9419× | 0.93× | ✅ |
| gzip | 194,538 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,124 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9517× | 0.95× | ✅ |
| connect | 18,329 | 20,536 | 0.8925× | 0.89× | ✅ |
| https | 106,767 | 109,316 | 0.9767× | 0.98× | ✅ |
| wss | 101,987 | 105,220 | 0.9693× | 0.97× | ✅ |
| atomic | 51,095 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,923 | 17,793 | 0.8950× | 0.89× | ✅ |
| http2-concurrent | 361,421 | 419,412 | 0.8617× | 0.85× | ✅ |
| websocket-64k | 90,227 | 159,938 | 0.5641× | 0.57× | ✅ |
| websocket-fragmented | 11,287 | 17,334 | 0.6511× | 0.65× | ✅ |
| upload | 417,196 | 1,260,680 | 0.3309× | 0.34× | ✅ |
| static | 33,355 | 64,813 | 0.5146× | 0.52× | ✅ |
| client | 18,958 | 20,465 | 0.9264× | 0.93× | ✅ |
| socket | 20,167 | 21,775 | 0.9262× | 0.93× | ✅ |
| pgsql | 23,274 | 25,379 | 0.9170× | 0.92× | ✅ |
| sqlite | 23,861 | 25,929 | 0.9203× | 0.92× | ✅ |
| curl | 84,394 | 87,835 | 0.9608× | 0.96× | ✅ |
| dns | 231,354 | 234,979 | 0.9846× | 0.99× | ✅ |
| file | 110,561 | 140,314 | 0.7880× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
