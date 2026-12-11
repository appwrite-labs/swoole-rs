# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b672d0f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,741 | 0.8833× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,706 | 0.9069× | 0.91× | ✅ |
| json | 22,148 | 23,582 | 0.9392× | 0.95× | ✅ |
| service-health | 16,504 | 18,351 | 0.8994× | 0.91× | ✅ |
| websocket | 7,001 | 8,478 | 0.8258× | 0.82× | ✅ |
| timer | 205,962 | 327,459 | 0.6290× | 0.63× | ✅ |
| app | 130,049 | 141,492 | 0.9191× | 0.92× | ✅ |
| http2 | 19,989 | 21,355 | 0.9360× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,414 | 0.9854× | 0.98× | ✅ |
| mysql | 50,712 | 52,073 | 0.9739× | 0.97× | ✅ |
| http-client | 35,556 | 37,710 | 0.9429× | 0.93× | ✅ |
| gzip | 194,668 | 197,420 | 0.9861× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,592 | 0.9921× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,922 | 0.9765× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,374 | 0.4982× | 0.5× | ✅ |
| udp | 7,730 | 8,113 | 0.9528× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,746 | 109,367 | 0.9760× | 0.98× | ✅ |
| wss | 102,117 | 105,233 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,899 | 17,835 | 0.8915× | 0.89× | ✅ |
| http2-concurrent | 359,726 | 422,097 | 0.8522× | 0.85× | ✅ |
| websocket-64k | 84,928 | 160,004 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,408 | 0.6513× | 0.65× | ✅ |
| upload | 417,450 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,261 | 64,767 | 0.5135× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,112 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,185 | 25,411 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,313 | 87,879 | 0.9594× | 0.96× | ✅ |
| dns | 231,268 | 234,868 | 0.9847× | 0.99× | ✅ |
| file | 104,093 | 134,259 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8372×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
