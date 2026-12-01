# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `4a62625` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,966 | 15,741 | 0.8872× | 0.89× | ✅ |
| echo-1k | 17,023 | 18,711 | 0.9097× | 0.91× | ✅ |
| json | 22,283 | 23,652 | 0.9421× | 0.95× | ✅ |
| service-health | 16,588 | 18,353 | 0.9039× | 0.91× | ✅ |
| websocket | 6,903 | 8,479 | 0.8142× | 0.81× | ✅ |
| timer | 205,941 | 328,164 | 0.6276× | 0.63× | ✅ |
| app | 130,644 | 141,726 | 0.9218× | 0.92× | ✅ |
| http2 | 19,975 | 21,365 | 0.9349× | 0.92× | ✅ |
| table | 223,116 | 247,602 | 0.9011× | 0.91× | ✅ |
| channel | 92,181 | 101,626 | 0.9071× | 0.9× | ✅ |
| task | 33,083 | 33,567 | 0.9856× | 0.98× | ✅ |
| mysql | 50,880 | 52,372 | 0.9715× | 0.97× | ✅ |
| http-client | 35,580 | 37,708 | 0.9436× | 0.93× | ✅ |
| gzip | 194,557 | 197,661 | 0.9843× | 0.99× | ✅ |
| websocket-deflate | 180,131 | 181,773 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,837 | 4,948 | 0.9776× | 0.96× | ✅ |
| tcp-eof | 5,290 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,744 | 8,137 | 0.9517× | 0.95× | ✅ |
| connect | 18,367 | 20,601 | 0.8916× | 0.89× | ✅ |
| https | 106,801 | 109,367 | 0.9765× | 0.98× | ✅ |
| wss | 102,011 | 105,242 | 0.9693× | 0.97× | ✅ |
| atomic | 51,102 | 51,709 | 0.9883× | 0.98× | ✅ |
| process-mode | 15,957 | 17,831 | 0.8949× | 0.89× | ✅ |
| http2-concurrent | 363,697 | 422,452 | 0.8609× | 0.85× | ✅ |
| websocket-64k | 90,267 | 159,999 | 0.5642× | 0.57× | ✅ |
| websocket-fragmented | 11,338 | 17,413 | 0.6511× | 0.65× | ✅ |
| upload | 417,603 | 1,260,750 | 0.3312× | 0.34× | ✅ |
| static | 33,283 | 64,829 | 0.5134× | 0.52× | ✅ |
| client | 18,985 | 20,469 | 0.9275× | 0.93× | ✅ |
| socket | 20,197 | 21,775 | 0.9275× | 0.93× | ✅ |
| pgsql | 23,278 | 25,379 | 0.9172× | 0.92× | ✅ |
| sqlite | 23,868 | 25,929 | 0.9205× | 0.92× | ✅ |
| curl | 84,244 | 87,989 | 0.9574× | 0.96× | ✅ |
| dns | 230,785 | 234,575 | 0.9838× | 0.99× | ✅ |
| file | 110,571 | 140,059 | 0.7895× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
