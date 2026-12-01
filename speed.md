# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d8e5bb8` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,977 | 15,792 | 0.8851× | 0.89× | ✅ |
| echo-1k | 17,039 | 18,758 | 0.9083× | 0.91× | ✅ |
| json | 22,301 | 23,703 | 0.9409× | 0.95× | ✅ |
| service-health | 16,581 | 18,349 | 0.9037× | 0.91× | ✅ |
| websocket | 6,930 | 8,502 | 0.8151× | 0.81× | ✅ |
| timer | 205,892 | 328,279 | 0.6272× | 0.63× | ✅ |
| app | 130,561 | 141,721 | 0.9213× | 0.92× | ✅ |
| http2 | 19,964 | 21,370 | 0.9342× | 0.92× | ✅ |
| table | 222,597 | 247,158 | 0.9006× | 0.91× | ✅ |
| channel | 92,174 | 101,630 | 0.9070× | 0.9× | ✅ |
| task | 33,073 | 33,571 | 0.9852× | 0.98× | ✅ |
| mysql | 50,827 | 52,382 | 0.9703× | 0.97× | ✅ |
| http-client | 35,520 | 37,710 | 0.9419× | 0.93× | ✅ |
| gzip | 194,538 | 197,665 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,124 | 181,777 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,945 | 0.9782× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,743 | 8,137 | 0.9516× | 0.95× | ✅ |
| connect | 18,369 | 20,601 | 0.8917× | 0.89× | ✅ |
| https | 106,790 | 109,367 | 0.9764× | 0.98× | ✅ |
| wss | 102,007 | 105,243 | 0.9693× | 0.97× | ✅ |
| atomic | 51,095 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,946 | 17,839 | 0.8939× | 0.89× | ✅ |
| http2-concurrent | 363,839 | 422,453 | 0.8613× | 0.85× | ✅ |
| websocket-64k | 90,267 | 159,999 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,338 | 17,413 | 0.6511× | 0.65× | ✅ |
| upload | 417,232 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,427 | 64,885 | 0.5152× | 0.52× | ✅ |
| client | 18,958 | 20,469 | 0.9262× | 0.93× | ✅ |
| socket | 20,164 | 21,776 | 0.9260× | 0.93× | ✅ |
| pgsql | 23,270 | 25,380 | 0.9169× | 0.92× | ✅ |
| sqlite | 23,861 | 25,929 | 0.9203× | 0.92× | ✅ |
| curl | 84,389 | 87,801 | 0.9611× | 0.96× | ✅ |
| dns | 231,145 | 234,466 | 0.9858× | 0.99× | ✅ |
| file | 110,561 | 140,059 | 0.7894× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
