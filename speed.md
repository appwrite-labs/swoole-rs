# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `e397279` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,033 | 15,792 | 0.8886× | 0.89× | ✅ |
| echo-1k | 17,082 | 18,762 | 0.9105× | 0.91× | ✅ |
| json | 22,353 | 23,703 | 0.9431× | 0.95× | ✅ |
| service-health | 16,633 | 18,353 | 0.9063× | 0.91× | ✅ |
| websocket | 6,999 | 8,502 | 0.8233× | 0.81× | ✅ |
| timer | 206,061 | 328,313 | 0.6276× | 0.63× | ✅ |
| app | 130,599 | 141,697 | 0.9217× | 0.92× | ✅ |
| http2 | 19,968 | 21,369 | 0.9345× | 0.92× | ✅ |
| table | 224,185 | 247,158 | 0.9071× | 0.91× | ✅ |
| channel | 92,226 | 101,630 | 0.9075× | 0.9× | ✅ |
| task | 33,051 | 33,464 | 0.9877× | 0.98× | ✅ |
| mysql | 50,845 | 52,164 | 0.9747× | 0.97× | ✅ |
| http-client | 35,592 | 37,698 | 0.9441× | 0.93× | ✅ |
| gzip | 194,464 | 197,424 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,097 | 181,596 | 0.9917× | 0.99× | ✅ |
| tcp-length | 4,794 | 4,922 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,266 | 10,365 | 0.5081× | 0.5× | ✅ |
| udp | 7,718 | 8,113 | 0.9513× | 0.95× | ✅ |
| connect | 18,593 | 20,601 | 0.9025× | 0.89× | ✅ |
| https | 106,899 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,112 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,147 | 51,709 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,052 | 17,832 | 0.9002× | 0.89× | ✅ |
| http2-concurrent | 360,750 | 422,456 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 90,336 | 160,003 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,420 | 17,413 | 0.6558× | 0.65× | ✅ |
| upload | 417,634 | 1,260,752 | 0.3313× | 0.34× | ✅ |
| static | 33,304 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,035 | 20,465 | 0.9301× | 0.93× | ✅ |
| socket | 20,244 | 21,776 | 0.9297× | 0.93× | ✅ |
| pgsql | 23,331 | 25,379 | 0.9193× | 0.92× | ✅ |
| sqlite | 23,893 | 25,929 | 0.9215× | 0.92× | ✅ |
| curl | 84,288 | 88,012 | 0.9577× | 0.96× | ✅ |
| dns | 230,931 | 234,572 | 0.9845× | 0.99× | ✅ |
| file | 110,165 | 139,688 | 0.7887× | 0.79× | ✅ |

Geometric mean 0.8413×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
