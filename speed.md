# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `9cc52f5` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,996 | 15,741 | 0.8891× | 0.89× | ✅ |
| echo-1k | 17,049 | 18,711 | 0.9112× | 0.91× | ✅ |
| json | 22,310 | 23,652 | 0.9433× | 0.95× | ✅ |
| service-health | 16,612 | 18,349 | 0.9054× | 0.91× | ✅ |
| websocket | 6,930 | 8,479 | 0.8173× | 0.81× | ✅ |
| timer | 206,090 | 328,285 | 0.6278× | 0.63× | ✅ |
| app | 131,011 | 141,675 | 0.9247× | 0.92× | ✅ |
| http2 | 20,012 | 21,365 | 0.9367× | 0.92× | ✅ |
| table | 224,100 | 247,602 | 0.9051× | 0.91× | ✅ |
| channel | 92,205 | 101,626 | 0.9073× | 0.9× | ✅ |
| task | 33,104 | 33,574 | 0.9860× | 0.98× | ✅ |
| mysql | 50,906 | 52,385 | 0.9718× | 0.97× | ✅ |
| http-client | 35,572 | 37,706 | 0.9434× | 0.93× | ✅ |
| gzip | 194,568 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,065 | 181,777 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,826 | 4,945 | 0.9760× | 0.96× | ✅ |
| tcp-eof | 5,279 | 10,388 | 0.5082× | 0.5× | ✅ |
| udp | 7,740 | 8,136 | 0.9513× | 0.95× | ✅ |
| connect | 18,433 | 20,601 | 0.8948× | 0.89× | ✅ |
| https | 106,830 | 109,367 | 0.9768× | 0.98× | ✅ |
| wss | 102,044 | 105,243 | 0.9696× | 0.97× | ✅ |
| atomic | 51,126 | 51,706 | 0.9888× | 0.98× | ✅ |
| process-mode | 16,011 | 17,839 | 0.8976× | 0.89× | ✅ |
| http2-concurrent | 363,475 | 422,451 | 0.8604× | 0.85× | ✅ |
| websocket-64k | 90,277 | 160,003 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,346 | 17,413 | 0.6516× | 0.65× | ✅ |
| upload | 417,619 | 1,260,746 | 0.3312× | 0.34× | ✅ |
| static | 33,301 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,016 | 20,469 | 0.9290× | 0.93× | ✅ |
| socket | 20,217 | 21,775 | 0.9284× | 0.93× | ✅ |
| pgsql | 23,300 | 25,383 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,938 | 25,914 | 0.9238× | 0.92× | ✅ |
| curl | 84,276 | 88,008 | 0.9576× | 0.96× | ✅ |
| dns | 231,457 | 234,878 | 0.9854× | 0.99× | ✅ |
| file | 111,809 | 140,055 | 0.7983× | 0.79× | ✅ |

Geometric mean 0.8411×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
