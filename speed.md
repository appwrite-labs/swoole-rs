# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,023 | 15,796 | 0.8878× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 7,022 | 8,496 | 0.8265× | 0.82× | ✅ |
| timer | 206,026 | 328,357 | 0.6274× | 0.63× | ✅ |
| app | 130,604 | 141,684 | 0.9218× | 0.92× | ✅ |
| http2 | 19,942 | 21,369 | 0.9332× | 0.92× | ✅ |
| table | 224,175 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,570 | 0.9871× | 0.98× | ✅ |
| mysql | 50,924 | 52,382 | 0.9722× | 0.97× | ✅ |
| http-client | 35,583 | 37,710 | 0.9436× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,896 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,046 | 17,823 | 0.9003× | 0.89× | ✅ |
| http2-concurrent | 360,891 | 422,450 | 0.8543× | 0.85× | ✅ |
| websocket-64k | 84,960 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,410 | 0.6554× | 0.65× | ✅ |
| upload | 417,648 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,404 | 64,885 | 0.5148× | 0.52× | ✅ |
| client | 19,026 | 20,469 | 0.9295× | 0.93× | ✅ |
| socket | 20,233 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,319 | 25,377 | 0.9189× | 0.92× | ✅ |
| sqlite | 23,887 | 25,914 | 0.9218× | 0.92× | ✅ |
| curl | 84,490 | 88,012 | 0.9600× | 0.96× | ✅ |
| dns | 231,226 | 234,695 | 0.9852× | 0.99× | ✅ |
| file | 110,151 | 139,970 | 0.7870× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
