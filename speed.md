# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `26f8a18` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,741 | 0.8833× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,706 | 0.9069× | 0.91× | ✅ |
| json | 22,148 | 23,582 | 0.9392× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,482 | 0.8254× | 0.82× | ✅ |
| timer | 205,874 | 327,447 | 0.6287× | 0.63× | ✅ |
| app | 130,100 | 141,576 | 0.9189× | 0.92× | ✅ |
| http2 | 19,995 | 21,350 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,928 | 33,524 | 0.9822× | 0.98× | ✅ |
| mysql | 50,717 | 52,295 | 0.9698× | 0.97× | ✅ |
| http-client | 35,516 | 37,709 | 0.9418× | 0.93× | ✅ |
| gzip | 194,784 | 197,661 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,730 | 8,137 | 0.9501× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,751 | 109,370 | 0.9761× | 0.98× | ✅ |
| wss | 102,113 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,904 | 17,839 | 0.8915× | 0.89× | ✅ |
| http2-concurrent | 359,867 | 422,109 | 0.8525× | 0.85× | ✅ |
| websocket-64k | 84,932 | 160,007 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,416 | 0.6509× | 0.65× | ✅ |
| upload | 417,433 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,330 | 64,836 | 0.5141× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,118 | 21,785 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,184 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,747 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,308 | 87,880 | 0.9594× | 0.96× | ✅ |
| dns | 231,091 | 234,687 | 0.9847× | 0.99× | ✅ |
| file | 104,172 | 134,341 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8368×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
