# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,792 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,754 | 0.9111× | 0.91× | ✅ |
| json | 22,280 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,637 | 18,351 | 0.9066× | 0.91× | ✅ |
| websocket | 7,021 | 8,509 | 0.8252× | 0.82× | ✅ |
| timer | 206,046 | 327,420 | 0.6293× | 0.63× | ✅ |
| app | 130,414 | 141,437 | 0.9221× | 0.92× | ✅ |
| http2 | 19,952 | 21,355 | 0.9343× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,089 | 33,521 | 0.9871× | 0.98× | ✅ |
| mysql | 50,848 | 52,291 | 0.9724× | 0.97× | ✅ |
| http-client | 35,596 | 37,713 | 0.9439× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,591 | 20,593 | 0.9028× | 0.89× | ✅ |
| https | 106,893 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,047 | 17,836 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 361,114 | 422,106 | 0.8555× | 0.85× | ✅ |
| websocket-64k | 84,959 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,416 | 0.6550× | 0.65× | ✅ |
| upload | 417,574 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,382 | 64,901 | 0.5143× | 0.52× | ✅ |
| client | 19,037 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,292 | 25,377 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,894 | 25,876 | 0.9234× | 0.92× | ✅ |
| curl | 84,411 | 87,861 | 0.9607× | 0.96× | ✅ |
| dns | 231,449 | 234,562 | 0.9867× | 0.99× | ✅ |
| file | 110,144 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
