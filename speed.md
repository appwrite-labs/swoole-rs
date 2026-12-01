# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `c51bfb0` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,959 | 15,744 | 0.8866× | 0.89× | ✅ |
| echo-1k | 17,016 | 18,707 | 0.9096× | 0.91× | ✅ |
| json | 22,279 | 23,648 | 0.9421× | 0.95× | ✅ |
| service-health | 16,581 | 18,349 | 0.9037× | 0.91× | ✅ |
| websocket | 6,907 | 8,479 | 0.8146× | 0.81× | ✅ |
| timer | 205,876 | 328,372 | 0.6270× | 0.63× | ✅ |
| app | 130,586 | 141,690 | 0.9216× | 0.92× | ✅ |
| http2 | 19,964 | 21,369 | 0.9342× | 0.92× | ✅ |
| table | 223,109 | 247,606 | 0.9011× | 0.91× | ✅ |
| channel | 92,174 | 101,630 | 0.9070× | 0.9× | ✅ |
| task | 33,077 | 33,574 | 0.9852× | 0.98× | ✅ |
| mysql | 50,827 | 52,369 | 0.9706× | 0.97× | ✅ |
| http-client | 35,523 | 37,706 | 0.9421× | 0.93× | ✅ |
| gzip | 194,538 | 197,661 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,124 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,385 | 0.5094× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9518× | 0.95× | ✅ |
| connect | 18,369 | 20,597 | 0.8918× | 0.89× | ✅ |
| https | 106,790 | 109,370 | 0.9764× | 0.98× | ✅ |
| wss | 102,007 | 105,229 | 0.9694× | 0.97× | ✅ |
| atomic | 51,095 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,945 | 17,839 | 0.8939× | 0.89× | ✅ |
| http2-concurrent | 363,835 | 422,459 | 0.8612× | 0.85× | ✅ |
| websocket-64k | 90,264 | 159,999 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,337 | 17,410 | 0.6512× | 0.65× | ✅ |
| upload | 417,236 | 1,260,746 | 0.3309× | 0.34× | ✅ |
| static | 33,427 | 64,885 | 0.5152× | 0.52× | ✅ |
| client | 18,958 | 20,469 | 0.9262× | 0.93× | ✅ |
| socket | 20,168 | 21,772 | 0.9263× | 0.93× | ✅ |
| pgsql | 23,273 | 25,376 | 0.9171× | 0.92× | ✅ |
| sqlite | 23,861 | 25,925 | 0.9204× | 0.92× | ✅ |
| curl | 84,394 | 87,831 | 0.9609× | 0.96× | ✅ |
| dns | 230,857 | 234,807 | 0.9832× | 0.99× | ✅ |
| file | 110,561 | 140,055 | 0.7894× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
