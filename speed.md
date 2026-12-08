# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bacfab` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,012 | 15,741 | 0.8902× | 0.89× | ✅ |
| echo-1k | 17,064 | 18,703 | 0.9124× | 0.91× | ✅ |
| json | 22,257 | 23,579 | 0.9439× | 0.95× | ✅ |
| service-health | 16,637 | 18,351 | 0.9066× | 0.91× | ✅ |
| websocket | 6,998 | 8,479 | 0.8253× | 0.82× | ✅ |
| timer | 206,092 | 327,554 | 0.6292× | 0.63× | ✅ |
| app | 130,412 | 141,197 | 0.9236× | 0.92× | ✅ |
| http2 | 19,943 | 21,355 | 0.9339× | 0.92× | ✅ |
| table | 222,581 | 247,216 | 0.9003× | 0.91× | ✅ |
| channel | 92,222 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,086 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,848 | 52,295 | 0.9723× | 0.97× | ✅ |
| http-client | 35,589 | 37,709 | 0.9438× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9520× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,888 | 109,365 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,139 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,046 | 17,826 | 0.9002× | 0.89× | ✅ |
| http2-concurrent | 360,986 | 422,099 | 0.8552× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,008 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,416 | 0.6549× | 0.65× | ✅ |
| upload | 417,578 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,335 | 64,825 | 0.5142× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,284 | 25,379 | 0.9174× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,404 | 88,028 | 0.9588× | 0.96× | ✅ |
| dns | 231,420 | 234,967 | 0.9849× | 0.99× | ✅ |
| file | 110,146 | 140,042 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
