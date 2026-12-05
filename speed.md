# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,758 | 0.9113× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 7,022 | 8,502 | 0.8259× | 0.82× | ✅ |
| timer | 205,967 | 328,473 | 0.6270× | 0.63× | ✅ |
| app | 130,600 | 141,714 | 0.9216× | 0.92× | ✅ |
| http2 | 19,950 | 21,365 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,139 | 33,570 | 0.9872× | 0.98× | ✅ |
| mysql | 50,924 | 52,381 | 0.9722× | 0.97× | ✅ |
| http-client | 35,594 | 37,710 | 0.9439× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,546 | 20,536 | 0.9031× | 0.89× | ✅ |
| https | 106,878 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,220 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,023 | 17,786 | 0.9009× | 0.89× | ✅ |
| http2-concurrent | 358,508 | 419,410 | 0.8548× | 0.85× | ✅ |
| websocket-64k | 84,915 | 159,942 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,331 | 0.6554× | 0.65× | ✅ |
| upload | 417,612 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,285 | 64,795 | 0.5137× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9296× | 0.93× | ✅ |
| socket | 20,230 | 21,775 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,322 | 25,379 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,364 | 88,013 | 0.9585× | 0.96× | ✅ |
| dns | 231,334 | 234,472 | 0.9866× | 0.99× | ✅ |
| file | 110,160 | 139,970 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
