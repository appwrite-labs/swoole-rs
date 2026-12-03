# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `33cf2a7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,758 | 0.9113× | 0.91× | ✅ |
| json | 22,348 | 23,699 | 0.9430× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,018 | 8,499 | 0.8258× | 0.82× | ✅ |
| timer | 205,977 | 328,359 | 0.6273× | 0.63× | ✅ |
| app | 130,609 | 141,683 | 0.9218× | 0.92× | ✅ |
| http2 | 19,951 | 21,366 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,574 | 0.9870× | 0.98× | ✅ |
| mysql | 50,924 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,590 | 37,709 | 0.9438× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,742 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,550 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,873 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,106 | 105,216 | 0.9704× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,024 | 17,790 | 0.9008× | 0.89× | ✅ |
| http2-concurrent | 358,550 | 419,419 | 0.8549× | 0.85× | ✅ |
| websocket-64k | 84,915 | 159,938 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,355 | 17,331 | 0.6552× | 0.65× | ✅ |
| upload | 417,612 | 1,260,676 | 0.3313× | 0.34× | ✅ |
| static | 33,310 | 64,820 | 0.5139× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,314 | 25,379 | 0.9186× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,370 | 87,831 | 0.9606× | 0.96× | ✅ |
| dns | 230,766 | 234,422 | 0.9844× | 0.99× | ✅ |
| file | 110,160 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
