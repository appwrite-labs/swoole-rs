# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `321fb6c` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,999 | 15,741 | 0.8893× | 0.89× | ✅ |
| echo-1k | 17,057 | 18,707 | 0.9118× | 0.91× | ✅ |
| json | 22,319 | 23,648 | 0.9438× | 0.95× | ✅ |
| service-health | 16,622 | 18,353 | 0.9057× | 0.91× | ✅ |
| websocket | 6,978 | 8,475 | 0.8233× | 0.81× | ✅ |
| timer | 206,116 | 328,262 | 0.6279× | 0.63× | ✅ |
| app | 130,549 | 141,729 | 0.9211× | 0.92× | ✅ |
| http2 | 19,969 | 21,365 | 0.9346× | 0.92× | ✅ |
| table | 224,110 | 247,602 | 0.9051× | 0.91× | ✅ |
| channel | 92,219 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,131 | 33,571 | 0.9869× | 0.98× | ✅ |
| mysql | 50,892 | 52,362 | 0.9719× | 0.97× | ✅ |
| http-client | 35,584 | 37,706 | 0.9437× | 0.93× | ✅ |
| gzip | 194,577 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,115 | 181,773 | 0.9909× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,948 | 0.9732× | 0.96× | ✅ |
| tcp-eof | 5,287 | 10,388 | 0.5090× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9511× | 0.95× | ✅ |
| connect | 18,659 | 20,601 | 0.9057× | 0.89× | ✅ |
| https | 106,901 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,108 | 105,243 | 0.9702× | 0.97× | ✅ |
| atomic | 51,143 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,038 | 17,836 | 0.8992× | 0.89× | ✅ |
| http2-concurrent | 360,928 | 422,460 | 0.8543× | 0.85× | ✅ |
| websocket-64k | 90,333 | 160,003 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,418 | 17,413 | 0.6557× | 0.65× | ✅ |
| upload | 417,639 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,458 | 64,892 | 0.5156× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,243 | 21,776 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,331 | 25,377 | 0.9194× | 0.92× | ✅ |
| sqlite | 23,889 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,282 | 88,012 | 0.9576× | 0.96× | ✅ |
| dns | 231,267 | 234,647 | 0.9856× | 0.99× | ✅ |
| file | 110,116 | 140,059 | 0.7862× | 0.79× | ✅ |

Geometric mean 0.8413×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
