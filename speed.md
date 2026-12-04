# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,796 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8262× | 0.82× | ✅ |
| timer | 206,076 | 328,491 | 0.6273× | 0.63× | ✅ |
| app | 130,607 | 141,674 | 0.9219× | 0.92× | ✅ |
| http2 | 19,946 | 21,366 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,574 | 0.9870× | 0.98× | ✅ |
| mysql | 50,924 | 52,382 | 0.9722× | 0.97× | ✅ |
| http-client | 35,590 | 37,706 | 0.9439× | 0.93× | ✅ |
| gzip | 194,591 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,137 | 0.9513× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,051 | 17,832 | 0.9001× | 0.89× | ✅ |
| http2-concurrent | 360,768 | 422,463 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,958 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,648 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,346 | 64,856 | 0.5141× | 0.52× | ✅ |
| client | 19,030 | 20,470 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,772 | 0.9293× | 0.93× | ✅ |
| pgsql | 23,319 | 25,377 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,364 | 88,013 | 0.9585× | 0.96× | ✅ |
| dns | 231,435 | 234,730 | 0.9860× | 0.99× | ✅ |
| file | 110,154 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
