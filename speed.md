# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,745 | 0.8894× | 0.89× | ✅ |
| echo-1k | 17,067 | 18,711 | 0.9122× | 0.91× | ✅ |
| json | 22,332 | 23,652 | 0.9442× | 0.95× | ✅ |
| service-health | 16,627 | 18,349 | 0.9061× | 0.91× | ✅ |
| websocket | 6,995 | 8,475 | 0.8254× | 0.82× | ✅ |
| timer | 206,075 | 328,230 | 0.6278× | 0.63× | ✅ |
| app | 130,617 | 141,691 | 0.9218× | 0.92× | ✅ |
| http2 | 19,947 | 21,366 | 0.9336× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,567 | 0.9871× | 0.98× | ✅ |
| mysql | 50,928 | 52,378 | 0.9723× | 0.97× | ✅ |
| http-client | 35,579 | 37,709 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,907 | 109,370 | 0.9775× | 0.98× | ✅ |
| wss | 102,129 | 105,239 | 0.9704× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,047 | 17,838 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 360,806 | 422,459 | 0.8541× | 0.85× | ✅ |
| websocket-64k | 84,958 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,659 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,317 | 64,827 | 0.5139× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,326 | 25,377 | 0.9192× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,371 | 87,926 | 0.9596× | 0.96× | ✅ |
| dns | 231,136 | 234,630 | 0.9851× | 0.99× | ✅ |
| file | 110,167 | 139,970 | 0.7871× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
