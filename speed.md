# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `245cf64` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,008 | 15,738 | 0.8901× | 0.89× | ✅ |
| echo-1k | 17,064 | 18,703 | 0.9124× | 0.91× | ✅ |
| json | 22,257 | 23,579 | 0.9439× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 6,998 | 8,482 | 0.8250× | 0.82× | ✅ |
| timer | 206,053 | 327,497 | 0.6292× | 0.63× | ✅ |
| app | 130,420 | 141,458 | 0.9220× | 0.92× | ✅ |
| http2 | 19,942 | 21,353 | 0.9339× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,088 | 33,520 | 0.9871× | 0.98× | ✅ |
| mysql | 50,848 | 52,291 | 0.9724× | 0.97× | ✅ |
| http-client | 35,600 | 37,711 | 0.9440× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9518× | 0.95× | ✅ |
| connect | 18,558 | 20,524 | 0.9042× | 0.89× | ✅ |
| https | 106,870 | 109,322 | 0.9776× | 0.98× | ✅ |
| wss | 102,106 | 105,227 | 0.9703× | 0.97× | ✅ |
| atomic | 51,139 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,024 | 17,788 | 0.9008× | 0.89× | ✅ |
| http2-concurrent | 359,087 | 419,449 | 0.8561× | 0.85× | ✅ |
| websocket-64k | 84,918 | 159,946 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,337 | 0.6550× | 0.65× | ✅ |
| upload | 417,542 | 1,260,593 | 0.3312× | 0.34× | ✅ |
| static | 33,292 | 64,811 | 0.5137× | 0.52× | ✅ |
| client | 19,037 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,782 | 0.9297× | 0.93× | ✅ |
| pgsql | 23,283 | 25,376 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,402 | 88,027 | 0.9588× | 0.96× | ✅ |
| dns | 231,419 | 234,382 | 0.9874× | 0.99× | ✅ |
| file | 110,148 | 140,038 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8400×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
