# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `14bb3e5` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,024 | 15,792 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,082 | 18,762 | 0.9104× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9060× | 0.91× | ✅ |
| websocket | 6,999 | 8,502 | 0.8233× | 0.81× | ✅ |
| timer | 206,040 | 328,302 | 0.6276× | 0.63× | ✅ |
| app | 130,605 | 141,706 | 0.9217× | 0.92× | ✅ |
| http2 | 19,981 | 21,369 | 0.9350× | 0.92× | ✅ |
| table | 224,183 | 247,158 | 0.9070× | 0.91× | ✅ |
| channel | 92,224 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,133 | 33,570 | 0.9870× | 0.98× | ✅ |
| mysql | 50,921 | 52,381 | 0.9721× | 0.97× | ✅ |
| http-client | 35,590 | 37,710 | 0.9438× | 0.93× | ✅ |
| gzip | 194,591 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,182 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,663 | 20,601 | 0.9059× | 0.89× | ✅ |
| https | 106,899 | 109,367 | 0.9774× | 0.98× | ✅ |
| wss | 102,112 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,145 | 51,709 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,044 | 17,838 | 0.8994× | 0.89× | ✅ |
| http2-concurrent | 360,993 | 422,458 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 90,331 | 160,000 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,420 | 17,413 | 0.6558× | 0.65× | ✅ |
| upload | 417,652 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,417 | 64,845 | 0.5153× | 0.52× | ✅ |
| client | 19,034 | 20,469 | 0.9299× | 0.93× | ✅ |
| socket | 20,247 | 21,775 | 0.9298× | 0.93× | ✅ |
| pgsql | 23,316 | 25,376 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,893 | 25,929 | 0.9215× | 0.92× | ✅ |
| curl | 84,285 | 88,012 | 0.9577× | 0.96× | ✅ |
| dns | 231,369 | 234,814 | 0.9853× | 0.99× | ✅ |
| file | 110,162 | 139,596 | 0.7892× | 0.79× | ✅ |

Geometric mean 0.8414×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
