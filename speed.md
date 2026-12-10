# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b5faa39` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,745 | 0.8828× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,703 | 0.9071× | 0.91× | ✅ |
| json | 22,149 | 23,579 | 0.9394× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,006 | 8,482 | 0.8259× | 0.82× | ✅ |
| timer | 205,958 | 327,521 | 0.6288× | 0.63× | ✅ |
| app | 130,074 | 141,486 | 0.9193× | 0.92× | ✅ |
| http2 | 19,991 | 21,355 | 0.9361× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,524 | 0.9822× | 0.98× | ✅ |
| mysql | 50,716 | 52,295 | 0.9698× | 0.97× | ✅ |
| http-client | 35,507 | 37,705 | 0.9417× | 0.93× | ✅ |
| gzip | 194,704 | 197,661 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,773 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,385 | 0.4977× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,576 | 20,593 | 0.9021× | 0.89× | ✅ |
| https | 106,751 | 109,361 | 0.9761× | 0.98× | ✅ |
| wss | 102,117 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,902 | 17,839 | 0.8914× | 0.89× | ✅ |
| http2-concurrent | 359,725 | 422,097 | 0.8522× | 0.85× | ✅ |
| websocket-64k | 84,927 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,416 | 0.6510× | 0.65× | ✅ |
| upload | 417,429 | 1,260,672 | 0.3311× | 0.34× | ✅ |
| static | 33,233 | 64,767 | 0.5131× | 0.52× | ✅ |
| client | 18,912 | 20,464 | 0.9242× | 0.93× | ✅ |
| socket | 20,113 | 21,785 | 0.9233× | 0.93× | ✅ |
| pgsql | 23,184 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,230 | 88,057 | 0.9565× | 0.96× | ✅ |
| dns | 231,125 | 234,749 | 0.9846× | 0.99× | ✅ |
| file | 104,160 | 134,341 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8366×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
