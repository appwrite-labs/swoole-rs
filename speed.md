# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,000 | 15,745 | 0.8892× | 0.89× | ✅ |
| echo-1k | 17,067 | 18,711 | 0.9122× | 0.91× | ✅ |
| json | 22,329 | 23,652 | 0.9441× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 6,995 | 8,475 | 0.8254× | 0.82× | ✅ |
| timer | 206,047 | 328,248 | 0.6277× | 0.63× | ✅ |
| app | 130,608 | 141,669 | 0.9219× | 0.92× | ✅ |
| http2 | 19,944 | 21,369 | 0.9333× | 0.92× | ✅ |
| table | 224,627 | 247,606 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,567 | 0.9872× | 0.98× | ✅ |
| mysql | 50,922 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,593 | 37,710 | 0.9439× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,362 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,239 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,047 | 17,839 | 0.8995× | 0.89× | ✅ |
| http2-concurrent | 360,783 | 422,461 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,958 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,664 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,306 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,030 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,230 | 21,776 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,318 | 25,376 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,365 | 88,013 | 0.9586× | 0.96× | ✅ |
| dns | 231,350 | 234,518 | 0.9865× | 0.99× | ✅ |
| file | 110,162 | 139,969 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
