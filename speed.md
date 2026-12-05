# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,000 | 15,745 | 0.8892× | 0.89× | ✅ |
| echo-1k | 17,067 | 18,711 | 0.9122× | 0.91× | ✅ |
| json | 22,329 | 23,652 | 0.9441× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 6,995 | 8,475 | 0.8254× | 0.82× | ✅ |
| timer | 206,086 | 328,403 | 0.6275× | 0.63× | ✅ |
| app | 130,621 | 141,666 | 0.9220× | 0.92× | ✅ |
| http2 | 19,949 | 21,365 | 0.9337× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,567 | 0.9872× | 0.98× | ✅ |
| mysql | 50,928 | 52,381 | 0.9723× | 0.97× | ✅ |
| http-client | 35,578 | 37,710 | 0.9435× | 0.93× | ✅ |
| gzip | 194,591 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,839 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 360,721 | 422,373 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,959 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,658 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,353 | 64,834 | 0.5144× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,319 | 25,372 | 0.9191× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,368 | 87,832 | 0.9606× | 0.96× | ✅ |
| dns | 231,419 | 234,757 | 0.9858× | 0.99× | ✅ |
| file | 110,158 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
