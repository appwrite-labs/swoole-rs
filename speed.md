# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,011 | 15,745 | 0.8899× | 0.89× | ✅ |
| echo-1k | 17,060 | 18,706 | 0.9120× | 0.91× | ✅ |
| json | 22,253 | 23,582 | 0.9436× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 6,994 | 8,486 | 0.8242× | 0.82× | ✅ |
| timer | 206,065 | 327,439 | 0.6293× | 0.63× | ✅ |
| app | 130,418 | 141,477 | 0.9218× | 0.92× | ✅ |
| http2 | 19,950 | 21,351 | 0.9344× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,088 | 33,524 | 0.9870× | 0.98× | ✅ |
| mysql | 50,848 | 52,295 | 0.9723× | 0.97× | ✅ |
| http-client | 35,592 | 37,709 | 0.9439× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9520× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,893 | 109,369 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,250 | 0.9704× | 0.97× | ✅ |
| atomic | 51,139 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,047 | 17,836 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,972 | 422,099 | 0.8552× | 0.85× | ✅ |
| websocket-64k | 84,963 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,419 | 0.6548× | 0.65× | ✅ |
| upload | 417,577 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,382 | 64,901 | 0.5143× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,285 | 25,377 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,403 | 88,009 | 0.9590× | 0.96× | ✅ |
| dns | 231,166 | 234,773 | 0.9846× | 0.99× | ✅ |
| file | 110,145 | 139,973 | 0.7869× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
