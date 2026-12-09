# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `38d806d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,031 | 15,796 | 0.8883× | 0.89× | ✅ |
| echo-1k | 17,083 | 18,757 | 0.9107× | 0.91× | ✅ |
| json | 22,279 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,633 | 18,355 | 0.9062× | 0.91× | ✅ |
| websocket | 7,017 | 8,505 | 0.8251× | 0.82× | ✅ |
| timer | 206,034 | 327,517 | 0.6291× | 0.63× | ✅ |
| app | 130,420 | 141,255 | 0.9233× | 0.92× | ✅ |
| http2 | 19,943 | 21,350 | 0.9341× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,086 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,852 | 52,291 | 0.9725× | 0.97× | ✅ |
| http-client | 35,592 | 37,711 | 0.9438× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,557 | 20,528 | 0.9040× | 0.89× | ✅ |
| https | 106,865 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,110 | 105,230 | 0.9703× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,024 | 17,793 | 0.9006× | 0.89× | ✅ |
| http2-concurrent | 359,035 | 419,454 | 0.8560× | 0.85× | ✅ |
| websocket-64k | 84,923 | 159,950 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,359 | 17,340 | 0.6551× | 0.65× | ✅ |
| upload | 417,541 | 1,260,593 | 0.3312× | 0.34× | ✅ |
| static | 33,339 | 64,858 | 0.5140× | 0.52× | ✅ |
| client | 19,037 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,293 | 25,377 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,894 | 25,891 | 0.9229× | 0.92× | ✅ |
| curl | 84,409 | 88,032 | 0.9588× | 0.96× | ✅ |
| dns | 231,370 | 234,896 | 0.9850× | 0.99× | ✅ |
| file | 110,146 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
