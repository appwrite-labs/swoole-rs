# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,495 | 0.8262× | 0.82× | ✅ |
| timer | 206,026 | 328,378 | 0.6274× | 0.63× | ✅ |
| app | 130,616 | 141,724 | 0.9216× | 0.92× | ✅ |
| http2 | 19,945 | 21,365 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,574 | 0.9869× | 0.98× | ✅ |
| mysql | 50,922 | 52,379 | 0.9722× | 0.97× | ✅ |
| http-client | 35,582 | 37,699 | 0.9438× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,367 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,047 | 17,836 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,662 | 422,452 | 0.8537× | 0.85× | ✅ |
| websocket-64k | 84,963 | 159,999 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,659 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,404 | 64,914 | 0.5146× | 0.52× | ✅ |
| client | 19,029 | 20,465 | 0.9299× | 0.93× | ✅ |
| socket | 20,230 | 21,776 | 0.9290× | 0.93× | ✅ |
| pgsql | 23,314 | 25,381 | 0.9185× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,368 | 88,008 | 0.9586× | 0.96× | ✅ |
| dns | 231,445 | 234,928 | 0.9852× | 0.99× | ✅ |
| file | 110,155 | 140,059 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
