# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,502 | 0.8255× | 0.82× | ✅ |
| timer | 206,049 | 328,691 | 0.6269× | 0.63× | ✅ |
| app | 130,611 | 141,597 | 0.9224× | 0.92× | ✅ |
| http2 | 19,941 | 21,368 | 0.9332× | 0.92× | ✅ |
| table | 224,179 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,574 | 0.9869× | 0.98× | ✅ |
| mysql | 50,925 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,579 | 37,710 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,233 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,050 | 17,832 | 0.9001× | 0.89× | ✅ |
| http2-concurrent | 360,658 | 422,456 | 0.8537× | 0.85× | ✅ |
| websocket-64k | 84,961 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,413 | 0.6550× | 0.65× | ✅ |
| upload | 417,645 | 1,260,751 | 0.3313× | 0.34× | ✅ |
| static | 33,324 | 64,834 | 0.5140× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,325 | 25,376 | 0.9192× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,378 | 88,007 | 0.9588× | 0.96× | ✅ |
| dns | 231,022 | 234,656 | 0.9845× | 0.99× | ✅ |
| file | 110,174 | 139,970 | 0.7871× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
