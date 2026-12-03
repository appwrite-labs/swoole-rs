# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,498 | 0.8259× | 0.82× | ✅ |
| timer | 206,003 | 328,394 | 0.6273× | 0.63× | ✅ |
| app | 130,628 | 141,727 | 0.9217× | 0.92× | ✅ |
| http2 | 19,951 | 21,365 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,574 | 0.9869× | 0.98× | ✅ |
| mysql | 50,924 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,582 | 37,707 | 0.9437× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,546 | 20,536 | 0.9031× | 0.89× | ✅ |
| https | 106,884 | 109,316 | 0.9778× | 0.98× | ✅ |
| wss | 102,110 | 105,216 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,023 | 17,796 | 0.9004× | 0.89× | ✅ |
| http2-concurrent | 358,551 | 419,419 | 0.8549× | 0.85× | ✅ |
| websocket-64k | 84,918 | 159,938 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,331 | 0.6554× | 0.65× | ✅ |
| upload | 417,612 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,321 | 64,831 | 0.5140× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,319 | 25,381 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,438 | 87,834 | 0.9613× | 0.96× | ✅ |
| dns | 231,173 | 234,284 | 0.9867× | 0.99× | ✅ |
| file | 110,152 | 140,055 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
