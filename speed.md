# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `805623a` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,144 | 23,633 | 0.9370× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,509 | 0.8228× | 0.82× | ✅ |
| timer | 205,903 | 327,608 | 0.6285× | 0.63× | ✅ |
| app | 130,118 | 141,559 | 0.9192× | 0.92× | ✅ |
| http2 | 20,003 | 21,354 | 0.9367× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,520 | 0.9823× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,503 | 37,711 | 0.9415× | 0.93× | ✅ |
| gzip | 194,737 | 197,665 | 0.9852× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,137 | 0.9494× | 0.95× | ✅ |
| connect | 18,572 | 20,593 | 0.9019× | 0.89× | ✅ |
| https | 106,751 | 109,369 | 0.9761× | 0.98× | ✅ |
| wss | 102,117 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,902 | 17,839 | 0.8914× | 0.89× | ✅ |
| http2-concurrent | 359,656 | 422,099 | 0.8521× | 0.85× | ✅ |
| websocket-64k | 84,932 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,420 | 0.6508× | 0.65× | ✅ |
| upload | 417,425 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,251 | 64,785 | 0.5132× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,118 | 21,786 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,183 | 25,411 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,308 | 88,057 | 0.9574× | 0.96× | ✅ |
| dns | 231,214 | 234,068 | 0.9878× | 0.99× | ✅ |
| file | 104,162 | 134,341 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8364×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
