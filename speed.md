# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a88d443` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,963 | 15,796 | 0.8840× | 0.89× | ✅ |
| echo-1k | 17,027 | 18,762 | 0.9075× | 0.91× | ✅ |
| json | 22,297 | 23,703 | 0.9407× | 0.95× | ✅ |
| service-health | 16,579 | 18,353 | 0.9033× | 0.91× | ✅ |
| websocket | 6,901 | 8,495 | 0.8124× | 0.81× | ✅ |
| timer | 206,133 | 329,339 | 0.6259× | 0.63× | ✅ |
| app | 130,462 | 141,783 | 0.9202× | 0.92× | ✅ |
| http2 | 19,856 | 21,366 | 0.9293× | 0.92× | ✅ |
| table | 222,598 | 247,158 | 0.9006× | 0.91× | ✅ |
| channel | 92,116 | 101,630 | 0.9064× | 0.9× | ✅ |
| task | 32,986 | 33,464 | 0.9857× | 0.98× | ✅ |
| mysql | 50,735 | 52,164 | 0.9726× | 0.97× | ✅ |
| http-client | 35,473 | 37,701 | 0.9409× | 0.93× | ✅ |
| gzip | 194,411 | 197,424 | 0.9847× | 0.99× | ✅ |
| websocket-deflate | 180,073 | 181,596 | 0.9916× | 0.99× | ✅ |
| tcp-length | 4,792 | 4,922 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,241 | 10,365 | 0.5056× | 0.5× | ✅ |
| udp | 7,717 | 8,114 | 0.9511× | 0.95× | ✅ |
| connect | 18,275 | 20,536 | 0.8899× | 0.89× | ✅ |
| https | 106,631 | 109,308 | 0.9755× | 0.98× | ✅ |
| wss | 101,827 | 105,220 | 0.9678× | 0.97× | ✅ |
| atomic | 51,080 | 51,709 | 0.9878× | 0.98× | ✅ |
| process-mode | 15,886 | 17,786 | 0.8932× | 0.89× | ✅ |
| http2-concurrent | 356,443 | 419,416 | 0.8499× | 0.85× | ✅ |
| websocket-64k | 90,201 | 159,938 | 0.5640× | 0.57× | ✅ |
| websocket-fragmented | 12,114 | 17,334 | 0.6988× | 0.7× | ✅ |
| upload | 417,139 | 1,260,680 | 0.3309× | 0.34× | ✅ |
| static | 33,107 | 64,754 | 0.5113× | 0.52× | ✅ |
| client | 18,939 | 20,469 | 0.9252× | 0.93× | ✅ |
| socket | 20,152 | 21,775 | 0.9255× | 0.93× | ✅ |
| pgsql | 23,249 | 25,378 | 0.9161× | 0.92× | ✅ |
| sqlite | 23,828 | 25,929 | 0.9190× | 0.92× | ✅ |
| curl | 84,378 | 87,812 | 0.9609× | 0.97× | ✅ |
| dns | 230,687 | 234,320 | 0.9845× | 0.99× | ✅ |
| file | 110,181 | 140,059 | 0.7867× | 0.79× | ✅ |

Geometric mean 0.8401×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
