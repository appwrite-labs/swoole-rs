# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,792 | 0.8882× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,762 | 0.9111× | 0.91× | ✅ |
| json | 22,348 | 23,703 | 0.9428× | 0.95× | ✅ |
| service-health | 16,627 | 18,353 | 0.9059× | 0.91× | ✅ |
| websocket | 7,018 | 8,499 | 0.8258× | 0.82× | ✅ |
| timer | 205,994 | 328,325 | 0.6274× | 0.63× | ✅ |
| app | 130,617 | 141,644 | 0.9222× | 0.92× | ✅ |
| http2 | 19,951 | 21,366 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,134 | 33,574 | 0.9869× | 0.98× | ✅ |
| mysql | 50,924 | 52,385 | 0.9721× | 0.97× | ✅ |
| http-client | 35,587 | 37,706 | 0.9438× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9515× | 0.95× | ✅ |
| connect | 18,583 | 20,601 | 0.9020× | 0.89× | ✅ |
| https | 106,896 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,046 | 17,835 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,834 | 422,457 | 0.8541× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,003 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,413 | 0.6551× | 0.65× | ✅ |
| upload | 417,662 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,306 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,323 | 25,376 | 0.9191× | 0.92× | ✅ |
| sqlite | 23,892 | 25,929 | 0.9214× | 0.92× | ✅ |
| curl | 84,377 | 87,831 | 0.9607× | 0.96× | ✅ |
| dns | 231,381 | 234,831 | 0.9853× | 0.99× | ✅ |
| file | 110,167 | 139,966 | 0.7871× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
