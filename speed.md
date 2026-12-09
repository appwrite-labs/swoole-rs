# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,008 | 15,741 | 0.8899× | 0.89× | ✅ |
| echo-1k | 17,064 | 18,703 | 0.9124× | 0.91× | ✅ |
| json | 22,256 | 23,579 | 0.9439× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 6,998 | 8,482 | 0.8250× | 0.82× | ✅ |
| timer | 206,072 | 327,405 | 0.6294× | 0.63× | ✅ |
| app | 130,417 | 141,595 | 0.9211× | 0.92× | ✅ |
| http2 | 19,947 | 21,351 | 0.9342× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,089 | 33,524 | 0.9870× | 0.98× | ✅ |
| mysql | 50,848 | 52,295 | 0.9723× | 0.97× | ✅ |
| http-client | 35,592 | 37,708 | 0.9439× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,746 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,591 | 20,593 | 0.9028× | 0.89× | ✅ |
| https | 106,893 | 109,369 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,700 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,051 | 17,816 | 0.9009× | 0.89× | ✅ |
| http2-concurrent | 361,019 | 422,099 | 0.8553× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,419 | 0.6548× | 0.65× | ✅ |
| upload | 417,574 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,382 | 64,901 | 0.5143× | 0.52× | ✅ |
| client | 19,033 | 20,468 | 0.9299× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,283 | 25,375 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,883 | 25,887 | 0.9226× | 0.92× | ✅ |
| curl | 84,406 | 87,848 | 0.9608× | 0.96× | ✅ |
| dns | 231,354 | 234,133 | 0.9881× | 0.99× | ✅ |
| file | 110,140 | 139,669 | 0.7886× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
