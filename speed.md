# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bacfab` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,008 | 15,745 | 0.8897× | 0.89× | ✅ |
| echo-1k | 17,064 | 18,703 | 0.9124× | 0.91× | ✅ |
| json | 22,257 | 23,582 | 0.9438× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 6,998 | 8,479 | 0.8253× | 0.82× | ✅ |
| timer | 206,030 | 327,450 | 0.6292× | 0.63× | ✅ |
| app | 130,405 | 141,505 | 0.9216× | 0.92× | ✅ |
| http2 | 19,946 | 21,351 | 0.9342× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,086 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,852 | 52,291 | 0.9725× | 0.97× | ✅ |
| http-client | 35,592 | 37,712 | 0.9438× | 0.93× | ✅ |
| gzip | 194,602 | 197,665 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9518× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,888 | 109,365 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,244 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,046 | 17,835 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 361,026 | 422,020 | 0.8555× | 0.85× | ✅ |
| websocket-64k | 84,961 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,419 | 0.6548× | 0.65× | ✅ |
| upload | 417,574 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,306 | 64,825 | 0.5138× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,284 | 25,377 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,406 | 88,027 | 0.9589× | 0.96× | ✅ |
| dns | 230,966 | 234,869 | 0.9834× | 0.99× | ✅ |
| file | 110,136 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
