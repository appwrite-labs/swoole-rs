# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,744 | 0.8895× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,707 | 0.9125× | 0.91× | ✅ |
| json | 22,333 | 23,648 | 0.9444× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 6,999 | 8,472 | 0.8261× | 0.82× | ✅ |
| timer | 206,013 | 328,217 | 0.6277× | 0.63× | ✅ |
| app | 130,593 | 141,690 | 0.9217× | 0.92× | ✅ |
| http2 | 19,941 | 21,368 | 0.9332× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,571 | 0.9870× | 0.98× | ✅ |
| mysql | 50,928 | 52,381 | 0.9723× | 0.97× | ✅ |
| http-client | 35,578 | 37,709 | 0.9435× | 0.93× | ✅ |
| gzip | 194,591 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,051 | 17,839 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,706 | 422,453 | 0.8538× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,413 | 0.6552× | 0.65× | ✅ |
| upload | 417,658 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,328 | 64,838 | 0.5140× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,322 | 25,377 | 0.9190× | 0.92× | ✅ |
| sqlite | 23,887 | 25,914 | 0.9218× | 0.92× | ✅ |
| curl | 84,368 | 87,781 | 0.9611× | 0.96× | ✅ |
| dns | 231,494 | 234,835 | 0.9858× | 0.99× | ✅ |
| file | 110,186 | 140,059 | 0.7867× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
