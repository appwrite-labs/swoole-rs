# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,741 | 0.8896× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,711 | 0.9123× | 0.91× | ✅ |
| json | 22,332 | 23,652 | 0.9442× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 6,995 | 8,479 | 0.8250× | 0.82× | ✅ |
| timer | 206,051 | 328,380 | 0.6275× | 0.63× | ✅ |
| app | 130,628 | 141,677 | 0.9220× | 0.92× | ✅ |
| http2 | 19,953 | 21,369 | 0.9338× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,574 | 0.9869× | 0.98× | ✅ |
| mysql | 50,928 | 52,385 | 0.9722× | 0.97× | ✅ |
| http-client | 35,590 | 37,709 | 0.9438× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,597 | 0.9024× | 0.89× | ✅ |
| https | 106,905 | 109,362 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,229 | 0.9706× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,831 | 0.8999× | 0.89× | ✅ |
| http2-concurrent | 360,720 | 422,451 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,649 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,335 | 64,816 | 0.5143× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,329 | 25,379 | 0.9192× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,372 | 88,013 | 0.9586× | 0.96× | ✅ |
| dns | 231,148 | 234,482 | 0.9858× | 0.99× | ✅ |
| file | 110,171 | 140,059 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
