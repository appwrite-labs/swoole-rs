# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,796 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,499 | 0.8258× | 0.82× | ✅ |
| timer | 206,000 | 328,337 | 0.6274× | 0.63× | ✅ |
| app | 130,613 | 141,753 | 0.9214× | 0.92× | ✅ |
| http2 | 19,948 | 21,365 | 0.9336× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,136 | 33,570 | 0.9871× | 0.98× | ✅ |
| mysql | 50,928 | 52,385 | 0.9722× | 0.97× | ✅ |
| http-client | 35,590 | 37,710 | 0.9438× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,742 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,549 | 20,536 | 0.9033× | 0.89× | ✅ |
| https | 106,878 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,216 | 0.9705× | 0.97× | ✅ |
| atomic | 51,137 | 51,709 | 0.9889× | 0.98× | ✅ |
| process-mode | 16,028 | 17,793 | 0.9008× | 0.89× | ✅ |
| http2-concurrent | 358,391 | 419,411 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,920 | 159,938 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,355 | 17,334 | 0.6551× | 0.65× | ✅ |
| upload | 417,609 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,368 | 64,878 | 0.5143× | 0.52× | ✅ |
| client | 19,026 | 20,465 | 0.9297× | 0.93× | ✅ |
| socket | 20,233 | 21,776 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,315 | 25,379 | 0.9187× | 0.92× | ✅ |
| sqlite | 23,887 | 25,929 | 0.9213× | 0.92× | ✅ |
| curl | 84,364 | 88,007 | 0.9586× | 0.96× | ✅ |
| dns | 231,140 | 234,729 | 0.9847× | 0.99× | ✅ |
| file | 110,158 | 139,970 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
