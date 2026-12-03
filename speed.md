# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `03d2cb0` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,758 | 0.9113× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9060× | 0.91× | ✅ |
| websocket | 7,018 | 8,502 | 0.8255× | 0.82× | ✅ |
| timer | 206,015 | 328,368 | 0.6274× | 0.63× | ✅ |
| app | 130,594 | 141,727 | 0.9214× | 0.92× | ✅ |
| http2 | 19,947 | 21,364 | 0.9337× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,573 | 0.9869× | 0.98× | ✅ |
| mysql | 50,924 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,590 | 37,708 | 0.9438× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,706 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,046 | 17,832 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,709 | 422,453 | 0.8538× | 0.85× | ✅ |
| websocket-64k | 84,963 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,414 | 0.6551× | 0.65× | ✅ |
| upload | 417,658 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,353 | 64,863 | 0.5142× | 0.52× | ✅ |
| client | 19,026 | 20,469 | 0.9295× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,320 | 25,376 | 0.9190× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,364 | 87,835 | 0.9605× | 0.96× | ✅ |
| dns | 231,434 | 234,408 | 0.9873× | 0.99× | ✅ |
| file | 110,164 | 140,059 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
