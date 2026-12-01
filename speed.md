# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `000683e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,024 | 15,792 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,074 | 18,762 | 0.9100× | 0.91× | ✅ |
| json | 22,337 | 23,703 | 0.9424× | 0.95× | ✅ |
| service-health | 16,612 | 18,353 | 0.9052× | 0.91× | ✅ |
| websocket | 6,960 | 8,495 | 0.8194× | 0.81× | ✅ |
| timer | 206,520 | 329,697 | 0.6264× | 0.63× | ✅ |
| app | 131,084 | 141,635 | 0.9255× | 0.92× | ✅ |
| http2 | 20,028 | 21,369 | 0.9372× | 0.92× | ✅ |
| table | 224,108 | 247,155 | 0.9068× | 0.91× | ✅ |
| channel | 92,209 | 101,631 | 0.9073× | 0.9× | ✅ |
| task | 33,112 | 33,571 | 0.9863× | 0.98× | ✅ |
| mysql | 50,914 | 52,382 | 0.9720× | 0.97× | ✅ |
| http-client | 35,619 | 37,709 | 0.9446× | 0.93× | ✅ |
| gzip | 194,585 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,154 | 181,777 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,826 | 4,945 | 0.9760× | 0.96× | ✅ |
| tcp-eof | 5,279 | 10,385 | 0.5083× | 0.5× | ✅ |
| udp | 7,743 | 8,136 | 0.9516× | 0.95× | ✅ |
| connect | 18,399 | 20,601 | 0.8931× | 0.89× | ✅ |
| https | 106,845 | 109,367 | 0.9769× | 0.98× | ✅ |
| wss | 102,055 | 105,243 | 0.9697× | 0.97× | ✅ |
| atomic | 51,130 | 51,709 | 0.9888× | 0.98× | ✅ |
| process-mode | 15,968 | 17,823 | 0.8959× | 0.89× | ✅ |
| http2-concurrent | 364,384 | 422,455 | 0.8625× | 0.85× | ✅ |
| websocket-64k | 90,291 | 160,000 | 0.5643× | 0.57× | ✅ |
| websocket-fragmented | 11,357 | 17,413 | 0.6522× | 0.65× | ✅ |
| upload | 417,629 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,276 | 64,816 | 0.5134× | 0.52× | ✅ |
| client | 19,014 | 20,469 | 0.9289× | 0.93× | ✅ |
| socket | 20,221 | 21,776 | 0.9286× | 0.93× | ✅ |
| pgsql | 23,309 | 25,376 | 0.9186× | 0.92× | ✅ |
| sqlite | 23,959 | 25,929 | 0.9240× | 0.92× | ✅ |
| curl | 84,280 | 88,009 | 0.9576× | 0.96× | ✅ |
| dns | 230,579 | 234,521 | 0.9832× | 0.99× | ✅ |
| file | 112,135 | 139,969 | 0.8011× | 0.79× | ✅ |

Geometric mean 0.8412×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
