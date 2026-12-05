# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,795 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,347 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8262× | 0.82× | ✅ |
| timer | 206,018 | 328,421 | 0.6273× | 0.63× | ✅ |
| app | 130,629 | 141,684 | 0.9220× | 0.92× | ✅ |
| http2 | 19,947 | 21,365 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,574 | 0.9870× | 0.98× | ✅ |
| mysql | 50,922 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,575 | 37,705 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,583 | 20,601 | 0.9020× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,239 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,047 | 17,838 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 360,800 | 422,461 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,959 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,648 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,299 | 64,809 | 0.5138× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,772 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,315 | 25,376 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,914 | 0.9218× | 0.92× | ✅ |
| curl | 84,279 | 88,007 | 0.9576× | 0.96× | ✅ |
| dns | 230,997 | 234,873 | 0.9835× | 0.99× | ✅ |
| file | 110,157 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8396×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
