# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,795 | 0.8885× | 0.89× | ✅ |
| echo-1k | 17,083 | 18,757 | 0.9107× | 0.91× | ✅ |
| json | 22,276 | 23,633 | 0.9426× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 7,017 | 8,509 | 0.8247× | 0.82× | ✅ |
| timer | 206,050 | 327,470 | 0.6292× | 0.63× | ✅ |
| app | 130,429 | 141,449 | 0.9221× | 0.92× | ✅ |
| http2 | 19,953 | 21,354 | 0.9344× | 0.92× | ✅ |
| table | 222,577 | 247,216 | 0.9003× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,524 | 0.9869× | 0.98× | ✅ |
| mysql | 50,848 | 52,263 | 0.9729× | 0.97× | ✅ |
| http-client | 35,592 | 37,711 | 0.9438× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,746 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,557 | 20,528 | 0.9040× | 0.89× | ✅ |
| https | 106,870 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,110 | 105,227 | 0.9704× | 0.97× | ✅ |
| atomic | 51,139 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,024 | 17,785 | 0.9010× | 0.89× | ✅ |
| http2-concurrent | 359,046 | 419,454 | 0.8560× | 0.85× | ✅ |
| websocket-64k | 84,917 | 159,950 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,337 | 0.6552× | 0.65× | ✅ |
| upload | 417,541 | 1,260,597 | 0.3312× | 0.34× | ✅ |
| static | 33,368 | 64,887 | 0.5142× | 0.52× | ✅ |
| client | 19,037 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,291 | 25,377 | 0.9178× | 0.92× | ✅ |
| sqlite | 23,894 | 25,891 | 0.9229× | 0.92× | ✅ |
| curl | 84,397 | 88,033 | 0.9587× | 0.96× | ✅ |
| dns | 231,643 | 234,868 | 0.9863× | 0.99× | ✅ |
| file | 110,142 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
