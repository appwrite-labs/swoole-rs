# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,745 | 0.8894× | 0.89× | ✅ |
| echo-1k | 17,067 | 18,711 | 0.9122× | 0.91× | ✅ |
| json | 22,329 | 23,652 | 0.9441× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 6,995 | 8,475 | 0.8254× | 0.82× | ✅ |
| timer | 206,061 | 328,260 | 0.6277× | 0.63× | ✅ |
| app | 130,604 | 141,779 | 0.9212× | 0.92× | ✅ |
| http2 | 19,952 | 21,365 | 0.9339× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,571 | 0.9871× | 0.98× | ✅ |
| mysql | 50,928 | 52,381 | 0.9723× | 0.97× | ✅ |
| http-client | 35,582 | 37,710 | 0.9436× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,549 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,878 | 109,311 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,216 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,023 | 17,780 | 0.9012× | 0.89× | ✅ |
| http2-concurrent | 358,400 | 419,410 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,919 | 159,938 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,334 | 0.6551× | 0.65× | ✅ |
| upload | 417,608 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,292 | 64,802 | 0.5137× | 0.52× | ✅ |
| client | 19,025 | 20,469 | 0.9295× | 0.93× | ✅ |
| socket | 20,234 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,321 | 25,376 | 0.9190× | 0.92× | ✅ |
| sqlite | 23,887 | 25,914 | 0.9218× | 0.92× | ✅ |
| curl | 84,368 | 87,831 | 0.9606× | 0.96× | ✅ |
| dns | 231,555 | 234,736 | 0.9864× | 0.99× | ✅ |
| file | 110,165 | 140,059 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
