# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d8e5bb8` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,978 | 15,792 | 0.8851× | 0.89× | ✅ |
| echo-1k | 17,039 | 18,758 | 0.9083× | 0.91× | ✅ |
| json | 22,302 | 23,699 | 0.9410× | 0.95× | ✅ |
| service-health | 16,581 | 18,349 | 0.9037× | 0.91× | ✅ |
| websocket | 6,926 | 8,499 | 0.8150× | 0.81× | ✅ |
| timer | 205,867 | 328,552 | 0.6266× | 0.63× | ✅ |
| app | 130,561 | 141,596 | 0.9221× | 0.92× | ✅ |
| http2 | 19,975 | 21,365 | 0.9349× | 0.92× | ✅ |
| table | 222,597 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,174 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,076 | 33,571 | 0.9853× | 0.98× | ✅ |
| mysql | 50,827 | 52,381 | 0.9703× | 0.97× | ✅ |
| http-client | 35,520 | 37,709 | 0.9419× | 0.93× | ✅ |
| gzip | 194,538 | 197,665 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,121 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9517× | 0.95× | ✅ |
| connect | 18,369 | 20,601 | 0.8917× | 0.89× | ✅ |
| https | 106,785 | 109,370 | 0.9764× | 0.98× | ✅ |
| wss | 102,005 | 105,239 | 0.9693× | 0.97× | ✅ |
| atomic | 51,092 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,947 | 17,839 | 0.8939× | 0.89× | ✅ |
| http2-concurrent | 363,805 | 422,458 | 0.8612× | 0.85× | ✅ |
| websocket-64k | 90,266 | 159,999 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,338 | 17,410 | 0.6513× | 0.65× | ✅ |
| upload | 417,236 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,427 | 64,885 | 0.5152× | 0.52× | ✅ |
| client | 18,958 | 20,469 | 0.9262× | 0.93× | ✅ |
| socket | 20,167 | 21,772 | 0.9263× | 0.93× | ✅ |
| pgsql | 23,272 | 25,377 | 0.9170× | 0.92× | ✅ |
| sqlite | 23,861 | 25,929 | 0.9203× | 0.92× | ✅ |
| curl | 84,391 | 87,830 | 0.9608× | 0.96× | ✅ |
| dns | 231,619 | 234,369 | 0.9883× | 0.99× | ✅ |
| file | 110,561 | 140,055 | 0.7894× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
