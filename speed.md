# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `2d48b86` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,981 | 15,792 | 0.8853× | 0.89× | ✅ |
| echo-1k | 17,039 | 18,762 | 0.9081× | 0.91× | ✅ |
| json | 22,302 | 23,703 | 0.9409× | 0.95× | ✅ |
| service-health | 16,581 | 18,353 | 0.9035× | 0.91× | ✅ |
| websocket | 6,926 | 8,499 | 0.8150× | 0.81× | ✅ |
| timer | 205,875 | 328,508 | 0.6267× | 0.63× | ✅ |
| app | 130,582 | 141,707 | 0.9215× | 0.92× | ✅ |
| http2 | 19,975 | 21,370 | 0.9347× | 0.92× | ✅ |
| table | 222,597 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,174 | 101,626 | 0.9070× | 0.9× | ✅ |
| task | 33,073 | 33,571 | 0.9852× | 0.98× | ✅ |
| mysql | 50,831 | 52,382 | 0.9704× | 0.97× | ✅ |
| http-client | 35,519 | 37,710 | 0.9419× | 0.93× | ✅ |
| gzip | 194,542 | 197,665 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,121 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,948 | 0.9776× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,744 | 8,136 | 0.9518× | 0.95× | ✅ |
| connect | 18,332 | 20,536 | 0.8927× | 0.89× | ✅ |
| https | 106,762 | 109,316 | 0.9766× | 0.98× | ✅ |
| wss | 101,987 | 105,220 | 0.9693× | 0.97× | ✅ |
| atomic | 51,095 | 51,709 | 0.9881× | 0.98× | ✅ |
| process-mode | 15,927 | 17,785 | 0.8955× | 0.89× | ✅ |
| http2-concurrent | 361,271 | 419,410 | 0.8614× | 0.85× | ✅ |
| websocket-64k | 90,225 | 159,938 | 0.5641× | 0.57× | ✅ |
| websocket-fragmented | 11,286 | 17,334 | 0.6511× | 0.65× | ✅ |
| upload | 417,196 | 1,260,680 | 0.3309× | 0.34× | ✅ |
| static | 33,419 | 64,878 | 0.5151× | 0.52× | ✅ |
| client | 18,955 | 20,469 | 0.9260× | 0.93× | ✅ |
| socket | 20,167 | 21,776 | 0.9261× | 0.93× | ✅ |
| pgsql | 23,271 | 25,380 | 0.9169× | 0.92× | ✅ |
| sqlite | 23,857 | 25,925 | 0.9202× | 0.92× | ✅ |
| curl | 84,393 | 88,008 | 0.9589× | 0.97× | ✅ |
| dns | 231,272 | 234,610 | 0.9858× | 0.99× | ✅ |
| file | 110,561 | 140,055 | 0.7894× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
