# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6a8d471` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,796 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,499 | 0.8258× | 0.82× | ✅ |
| timer | 205,969 | 328,327 | 0.6273× | 0.63× | ✅ |
| app | 130,631 | 141,651 | 0.9222× | 0.92× | ✅ |
| http2 | 19,950 | 21,365 | 0.9338× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,626 | 0.9074× | 0.9× | ✅ |
| task | 33,135 | 33,571 | 0.9870× | 0.98× | ✅ |
| mysql | 50,924 | 52,379 | 0.9722× | 0.97× | ✅ |
| http-client | 35,578 | 37,705 | 0.9436× | 0.93× | ✅ |
| gzip | 194,588 | 197,665 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,742 | 8,136 | 0.9516× | 0.95× | ✅ |
| connect | 18,549 | 20,532 | 0.9034× | 0.89× | ✅ |
| https | 106,882 | 109,316 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,216 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,027 | 17,793 | 0.9008× | 0.89× | ✅ |
| http2-concurrent | 358,571 | 419,410 | 0.8549× | 0.85× | ✅ |
| websocket-64k | 84,920 | 159,938 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,355 | 17,334 | 0.6551× | 0.65× | ✅ |
| upload | 417,608 | 1,260,680 | 0.3313× | 0.34× | ✅ |
| static | 33,368 | 64,878 | 0.5143× | 0.52× | ✅ |
| client | 19,029 | 20,469 | 0.9297× | 0.93× | ✅ |
| socket | 20,234 | 21,775 | 0.9292× | 0.93× | ✅ |
| pgsql | 23,317 | 25,377 | 0.9188× | 0.92× | ✅ |
| sqlite | 23,884 | 25,929 | 0.9211× | 0.92× | ✅ |
| curl | 84,369 | 88,009 | 0.9586× | 0.96× | ✅ |
| dns | 230,963 | 234,367 | 0.9855× | 0.99× | ✅ |
| file | 110,163 | 140,317 | 0.7851× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
