# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `33cf2a7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,795 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,496 | 0.8260× | 0.82× | ✅ |
| timer | 205,997 | 328,402 | 0.6273× | 0.63× | ✅ |
| app | 130,605 | 141,698 | 0.9217× | 0.92× | ✅ |
| http2 | 19,946 | 21,366 | 0.9335× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,574 | 0.9870× | 0.98× | ✅ |
| mysql | 50,914 | 52,385 | 0.9719× | 0.97× | ✅ |
| http-client | 35,594 | 37,709 | 0.9439× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,597 | 0.9024× | 0.89× | ✅ |
| https | 106,900 | 109,362 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9704× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,836 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,799 | 422,460 | 0.8540× | 0.85× | ✅ |
| websocket-64k | 84,958 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,649 | 1,260,746 | 0.3313× | 0.34× | ✅ |
| static | 33,382 | 64,921 | 0.5142× | 0.52× | ✅ |
| client | 19,029 | 20,470 | 0.9296× | 0.93× | ✅ |
| socket | 20,230 | 21,772 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,317 | 25,377 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,366 | 87,831 | 0.9605× | 0.96× | ✅ |
| dns | 231,080 | 234,772 | 0.9843× | 0.99× | ✅ |
| file | 110,158 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
