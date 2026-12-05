# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 7,022 | 8,498 | 0.8263× | 0.82× | ✅ |
| timer | 206,019 | 328,287 | 0.6276× | 0.63× | ✅ |
| app | 130,655 | 141,431 | 0.9238× | 0.92× | ✅ |
| http2 | 19,946 | 21,365 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,139 | 33,574 | 0.9871× | 0.98× | ✅ |
| mysql | 50,924 | 52,365 | 0.9725× | 0.97× | ✅ |
| http-client | 35,594 | 37,709 | 0.9439× | 0.93× | ✅ |
| gzip | 194,591 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,774 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,546 | 20,536 | 0.9031× | 0.89× | ✅ |
| https | 106,878 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,216 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,024 | 17,796 | 0.9004× | 0.89× | ✅ |
| http2-concurrent | 358,551 | 419,423 | 0.8549× | 0.85× | ✅ |
| websocket-64k | 84,915 | 159,942 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,331 | 0.6555× | 0.65× | ✅ |
| upload | 417,612 | 1,260,676 | 0.3313× | 0.34× | ✅ |
| static | 33,310 | 64,820 | 0.5139× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,230 | 21,775 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,325 | 25,380 | 0.9190× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,374 | 88,013 | 0.9587× | 0.96× | ✅ |
| dns | 231,612 | 234,827 | 0.9863× | 0.99× | ✅ |
| file | 110,157 | 139,966 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
