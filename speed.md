# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `2d3382f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,970 | 15,792 | 0.8846× | 0.89× | ✅ |
| echo-1k | 17,028 | 18,762 | 0.9076× | 0.91× | ✅ |
| json | 22,292 | 23,703 | 0.9405× | 0.95× | ✅ |
| service-health | 16,570 | 18,349 | 0.9031× | 0.91× | ✅ |
| websocket | 6,915 | 8,499 | 0.8136× | 0.81× | ✅ |
| timer | 205,856 | 328,309 | 0.6270× | 0.63× | ✅ |
| app | 130,546 | 141,679 | 0.9214× | 0.92× | ✅ |
| http2 | 19,883 | 21,365 | 0.9306× | 0.92× | ✅ |
| table | 222,586 | 247,154 | 0.9006× | 0.91× | ✅ |
| channel | 92,163 | 101,626 | 0.9069× | 0.9× | ✅ |
| task | 33,066 | 33,567 | 0.9851× | 0.98× | ✅ |
| mysql | 50,817 | 52,385 | 0.9701× | 0.97× | ✅ |
| http-client | 35,508 | 37,706 | 0.9417× | 0.93× | ✅ |
| gzip | 194,526 | 197,661 | 0.9841× | 0.99× | ✅ |
| websocket-deflate | 180,105 | 181,773 | 0.9908× | 0.99× | ✅ |
| tcp-length | 4,829 | 4,948 | 0.9759× | 0.96× | ✅ |
| tcp-eof | 5,282 | 10,388 | 0.5085× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9511× | 0.95× | ✅ |
| connect | 18,330 | 20,601 | 0.8898× | 0.89× | ✅ |
| https | 106,767 | 109,370 | 0.9762× | 0.98× | ✅ |
| wss | 101,981 | 105,239 | 0.9690× | 0.97× | ✅ |
| atomic | 51,081 | 51,709 | 0.9878× | 0.98× | ✅ |
| process-mode | 15,924 | 17,839 | 0.8927× | 0.89× | ✅ |
| http2-concurrent | 358,558 | 422,459 | 0.8487× | 0.85× | ✅ |
| websocket-64k | 90,250 | 159,999 | 0.5641× | 0.57× | ✅ |
| websocket-fragmented | 11,306 | 17,410 | 0.6494× | 0.65× | ✅ |
| upload | 417,180 | 1,260,751 | 0.3309× | 0.34× | ✅ |
| static | 33,402 | 64,892 | 0.5147× | 0.52× | ✅ |
| client | 18,947 | 20,469 | 0.9257× | 0.93× | ✅ |
| socket | 20,157 | 21,776 | 0.9257× | 0.93× | ✅ |
| pgsql | 23,261 | 25,378 | 0.9166× | 0.92× | ✅ |
| sqlite | 23,846 | 25,929 | 0.9197× | 0.92× | ✅ |
| curl | 84,384 | 88,010 | 0.9588× | 0.97× | ✅ |
| dns | 230,838 | 234,366 | 0.9849× | 0.99× | ✅ |
| file | 110,550 | 140,059 | 0.7893× | 0.79× | ✅ |

Geometric mean 0.8389×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
