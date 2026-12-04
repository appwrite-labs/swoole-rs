# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,004 | 15,741 | 0.8896× | 0.89× | ✅ |
| echo-1k | 17,071 | 18,711 | 0.9123× | 0.91× | ✅ |
| json | 22,329 | 23,652 | 0.9441× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9057× | 0.91× | ✅ |
| websocket | 6,995 | 8,475 | 0.8254× | 0.82× | ✅ |
| timer | 206,176 | 328,293 | 0.6280× | 0.63× | ✅ |
| app | 130,608 | 141,694 | 0.9218× | 0.92× | ✅ |
| http2 | 19,946 | 21,365 | 0.9336× | 0.92× | ✅ |
| table | 224,627 | 247,602 | 0.9072× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,571 | 0.9871× | 0.98× | ✅ |
| mysql | 50,928 | 52,381 | 0.9722× | 0.97× | ✅ |
| http-client | 35,594 | 37,709 | 0.9439× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,129 | 105,239 | 0.9704× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,047 | 17,839 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 360,756 | 422,463 | 0.8539× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,413 | 0.6552× | 0.65× | ✅ |
| upload | 417,648 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,324 | 64,834 | 0.5140× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,230 | 21,775 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,315 | 25,379 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,368 | 88,010 | 0.9586× | 0.96× | ✅ |
| dns | 230,845 | 234,901 | 0.9827× | 0.99× | ✅ |
| file | 110,155 | 140,055 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
