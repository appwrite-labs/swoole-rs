# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,796 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,502 | 0.8255× | 0.82× | ✅ |
| timer | 205,975 | 328,340 | 0.6273× | 0.63× | ✅ |
| app | 130,623 | 141,666 | 0.9220× | 0.92× | ✅ |
| http2 | 19,947 | 21,365 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,574 | 0.9869× | 0.98× | ✅ |
| mysql | 50,924 | 52,382 | 0.9722× | 0.97× | ✅ |
| http-client | 35,575 | 37,706 | 0.9435× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,546 | 20,536 | 0.9031× | 0.89× | ✅ |
| https | 106,878 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,220 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,024 | 17,776 | 0.9015× | 0.89× | ✅ |
| http2-concurrent | 358,405 | 419,412 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,915 | 159,938 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,355 | 17,331 | 0.6552× | 0.65× | ✅ |
| upload | 417,609 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,361 | 64,871 | 0.5143× | 0.52× | ✅ |
| client | 19,026 | 20,469 | 0.9295× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,314 | 25,379 | 0.9186× | 0.92× | ✅ |
| sqlite | 23,884 | 25,928 | 0.9211× | 0.92× | ✅ |
| curl | 84,368 | 88,010 | 0.9586× | 0.96× | ✅ |
| dns | 231,361 | 234,625 | 0.9861× | 0.99× | ✅ |
| file | 110,162 | 140,055 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
