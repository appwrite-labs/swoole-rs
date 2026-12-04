# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,000 | 15,745 | 0.8892× | 0.89× | ✅ |
| echo-1k | 17,067 | 18,711 | 0.9121× | 0.91× | ✅ |
| json | 22,333 | 23,652 | 0.9442× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 6,995 | 8,472 | 0.8257× | 0.82× | ✅ |
| timer | 206,048 | 328,273 | 0.6277× | 0.63× | ✅ |
| app | 130,651 | 141,687 | 0.9221× | 0.92× | ✅ |
| http2 | 19,946 | 21,366 | 0.9336× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,139 | 33,564 | 0.9873× | 0.98× | ✅ |
| mysql | 50,911 | 52,381 | 0.9719× | 0.97× | ✅ |
| http-client | 35,579 | 37,708 | 0.9435× | 0.93× | ✅ |
| gzip | 194,591 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,597 | 0.9024× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,835 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,770 | 422,462 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,960 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,411 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,663 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,382 | 64,892 | 0.5144× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,328 | 25,376 | 0.9193× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,329 | 88,009 | 0.9582× | 0.96× | ✅ |
| dns | 231,116 | 234,570 | 0.9853× | 0.99× | ✅ |
| file | 110,166 | 140,059 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
