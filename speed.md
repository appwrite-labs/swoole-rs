# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `0ddd304` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,053 | 15,744 | 0.8926× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,706 | 0.9138× | 0.91× | ✅ |
| json | 22,286 | 23,582 | 0.9451× | 0.95× | ✅ |
| service-health | 16,648 | 18,355 | 0.9070× | 0.91× | ✅ |
| websocket | 7,001 | 8,482 | 0.8254× | 0.82× | ✅ |
| timer | 206,044 | 327,434 | 0.6293× | 0.63× | ✅ |
| app | 130,478 | 141,485 | 0.9222× | 0.92× | ✅ |
| http2 | 19,963 | 21,350 | 0.9350× | 0.92× | ✅ |
| table | 222,592 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,198 | 101,618 | 0.9073× | 0.9× | ✅ |
| task | 33,059 | 33,520 | 0.9862× | 0.98× | ✅ |
| mysql | 50,852 | 52,291 | 0.9725× | 0.97× | ✅ |
| http-client | 35,596 | 37,712 | 0.9439× | 0.93× | ✅ |
| gzip | 194,510 | 197,661 | 0.9841× | 0.99× | ✅ |
| websocket-deflate | 180,163 | 181,777 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,597 | 20,589 | 0.9032× | 0.89× | ✅ |
| https | 106,871 | 109,369 | 0.9772× | 0.98× | ✅ |
| wss | 102,116 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,158 | 51,703 | 0.9894× | 0.98× | ✅ |
| process-mode | 16,035 | 17,836 | 0.8990× | 0.89× | ✅ |
| http2-concurrent | 359,437 | 422,097 | 0.8515× | 0.85× | ✅ |
| websocket-64k | 84,932 | 160,007 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,416 | 0.6509× | 0.65× | ✅ |
| upload | 417,553 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,367 | 64,901 | 0.5141× | 0.52× | ✅ |
| client | 19,052 | 20,468 | 0.9308× | 0.93× | ✅ |
| socket | 20,257 | 21,785 | 0.9299× | 0.93× | ✅ |
| pgsql | 23,311 | 25,414 | 0.9172× | 0.92× | ✅ |
| sqlite | 23,878 | 25,916 | 0.9214× | 0.92× | ✅ |
| curl | 84,474 | 88,024 | 0.9597× | 0.96× | ✅ |
| dns | 231,533 | 234,490 | 0.9874× | 0.99× | ✅ |
| file | 104,300 | 134,272 | 0.7768× | 0.79× | ✅ |

Geometric mean 0.8388×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
