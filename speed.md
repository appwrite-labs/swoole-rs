# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a3507e7` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,961 | 15,796 | 0.8838× | 0.89× | ✅ |
| echo-1k | 17,029 | 18,762 | 0.9076× | 0.91× | ✅ |
| json | 22,283 | 23,703 | 0.9401× | 0.95× | ✅ |
| service-health | 16,561 | 18,353 | 0.9024× | 0.91× | ✅ |
| websocket | 6,900 | 8,495 | 0.8123× | 0.81× | ✅ |
| timer | 206,028 | 329,184 | 0.6259× | 0.63× | ✅ |
| app | 130,519 | 141,327 | 0.9235× | 0.92× | ✅ |
| http2 | 19,846 | 21,369 | 0.9287× | 0.92× | ✅ |
| table | 222,580 | 247,158 | 0.9006× | 0.91× | ✅ |
| channel | 92,094 | 101,630 | 0.9062× | 0.9× | ✅ |
| task | 32,985 | 33,464 | 0.9857× | 0.98× | ✅ |
| mysql | 50,742 | 52,168 | 0.9727× | 0.97× | ✅ |
| http-client | 35,481 | 37,697 | 0.9412× | 0.93× | ✅ |
| gzip | 194,406 | 197,420 | 0.9847× | 0.99× | ✅ |
| websocket-deflate | 180,072 | 181,592 | 0.9916× | 0.99× | ✅ |
| tcp-length | 4,791 | 4,922 | 0.9734× | 0.96× | ✅ |
| tcp-eof | 5,240 | 10,362 | 0.5057× | 0.5× | ✅ |
| udp | 7,716 | 8,113 | 0.9511× | 0.95× | ✅ |
| connect | 18,269 | 20,536 | 0.8896× | 0.89× | ✅ |
| https | 106,639 | 109,308 | 0.9756× | 0.98× | ✅ |
| wss | 101,823 | 105,216 | 0.9677× | 0.97× | ✅ |
| atomic | 51,075 | 51,709 | 0.9877× | 0.98× | ✅ |
| process-mode | 15,883 | 17,790 | 0.8928× | 0.89× | ✅ |
| http2-concurrent | 356,355 | 419,418 | 0.8496× | 0.85× | ✅ |
| websocket-64k | 90,195 | 159,938 | 0.5639× | 0.57× | ✅ |
| websocket-fragmented | 12,113 | 17,331 | 0.6989× | 0.7× | ✅ |
| upload | 417,146 | 1,260,680 | 0.3309× | 0.34× | ✅ |
| static | 33,107 | 64,754 | 0.5113× | 0.52× | ✅ |
| client | 18,941 | 20,469 | 0.9254× | 0.93× | ✅ |
| socket | 20,151 | 21,775 | 0.9254× | 0.93× | ✅ |
| pgsql | 23,251 | 25,380 | 0.9161× | 0.92× | ✅ |
| sqlite | 23,835 | 25,929 | 0.9193× | 0.92× | ✅ |
| curl | 84,377 | 88,012 | 0.9587× | 0.97× | ✅ |
| dns | 231,188 | 234,646 | 0.9853× | 0.99× | ✅ |
| file | 110,277 | 140,059 | 0.7874× | 0.79× | ✅ |

Geometric mean 0.8401×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
