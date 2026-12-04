# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,000 | 15,745 | 0.8892× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,708 | 0.9125× | 0.91× | ✅ |
| json | 22,332 | 23,648 | 0.9443× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 6,999 | 8,475 | 0.8258× | 0.82× | ✅ |
| timer | 206,071 | 328,278 | 0.6277× | 0.63× | ✅ |
| app | 130,615 | 141,698 | 0.9218× | 0.92× | ✅ |
| http2 | 19,954 | 21,370 | 0.9338× | 0.92× | ✅ |
| table | 224,623 | 247,606 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,574 | 0.9869× | 0.98× | ✅ |
| mysql | 50,924 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,577 | 37,702 | 0.9437× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,742 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,597 | 0.9024× | 0.89× | ✅ |
| https | 106,905 | 109,359 | 0.9776× | 0.98× | ✅ |
| wss | 102,133 | 105,239 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,051 | 17,839 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,754 | 422,465 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,958 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,664 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,382 | 64,892 | 0.5144× | 0.52× | ✅ |
| client | 19,032 | 20,469 | 0.9298× | 0.93× | ✅ |
| socket | 20,230 | 21,772 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,378 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 88,011 | 0.9586× | 0.96× | ✅ |
| dns | 230,971 | 234,452 | 0.9852× | 0.99× | ✅ |
| file | 110,182 | 140,055 | 0.7867× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
