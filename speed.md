# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,792 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,757 | 0.9113× | 0.91× | ✅ |
| json | 22,347 | 23,700 | 0.9429× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,022 | 8,499 | 0.8263× | 0.82× | ✅ |
| timer | 205,992 | 328,324 | 0.6274× | 0.63× | ✅ |
| app | 130,620 | 141,652 | 0.9221× | 0.92× | ✅ |
| http2 | 19,956 | 21,363 | 0.9341× | 0.92× | ✅ |
| table | 223,667 | 247,154 | 0.9050× | 0.91× | ✅ |
| channel | 92,216 | 101,622 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,574 | 0.9869× | 0.98× | ✅ |
| mysql | 50,924 | 52,386 | 0.9721× | 0.97× | ✅ |
| http-client | 35,587 | 37,703 | 0.9439× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,583 | 20,593 | 0.9024× | 0.89× | ✅ |
| https | 106,907 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,842 | 0.8994× | 0.89× | ✅ |
| http2-concurrent | 360,830 | 422,430 | 0.8542× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,004 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,652 | 1,260,756 | 0.3313× | 0.34× | ✅ |
| static | 33,375 | 64,885 | 0.5144× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,318 | 25,409 | 0.9177× | 0.92× | ✅ |
| sqlite | 23,883 | 25,925 | 0.9213× | 0.92× | ✅ |
| curl | 84,365 | 88,013 | 0.9586× | 0.96× | ✅ |
| dns | 231,367 | 234,697 | 0.9858× | 0.99× | ✅ |
| file | 110,280 | 140,213 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
