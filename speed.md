# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `5dd8c33` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,022 | 15,795 | 0.8877× | 0.89× | ✅ |
| echo-1k | 17,082 | 18,762 | 0.9105× | 0.91× | ✅ |
| json | 22,343 | 23,703 | 0.9426× | 0.95× | ✅ |
| service-health | 16,622 | 18,353 | 0.9057× | 0.91× | ✅ |
| websocket | 6,999 | 8,499 | 0.8236× | 0.81× | ✅ |
| timer | 206,017 | 328,289 | 0.6275× | 0.63× | ✅ |
| app | 130,613 | 141,648 | 0.9221× | 0.92× | ✅ |
| http2 | 19,946 | 21,369 | 0.9334× | 0.92× | ✅ |
| table | 224,178 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,219 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,137 | 33,571 | 0.9871× | 0.98× | ✅ |
| mysql | 50,927 | 52,378 | 0.9723× | 0.97× | ✅ |
| http-client | 35,585 | 37,710 | 0.9436× | 0.93× | ✅ |
| gzip | 194,583 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,117 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,585 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,892 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,113 | 105,239 | 0.9703× | 0.97× | ✅ |
| atomic | 51,136 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,046 | 17,842 | 0.8993× | 0.89× | ✅ |
| http2-concurrent | 360,811 | 422,451 | 0.8541× | 0.85× | ✅ |
| websocket-64k | 90,342 | 159,999 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,420 | 17,413 | 0.6558× | 0.65× | ✅ |
| upload | 417,641 | 1,260,751 | 0.3313× | 0.34× | ✅ |
| static | 33,306 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,028 | 20,469 | 0.9296× | 0.93× | ✅ |
| socket | 20,238 | 21,776 | 0.9294× | 0.93× | ✅ |
| pgsql | 23,316 | 25,379 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,286 | 88,010 | 0.9577× | 0.96× | ✅ |
| dns | 231,300 | 234,578 | 0.9860× | 0.99× | ✅ |
| file | 110,174 | 140,059 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8411×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
