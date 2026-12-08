# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bacfab` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,792 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,754 | 0.9111× | 0.91× | ✅ |
| json | 22,280 | 23,630 | 0.9429× | 0.95× | ✅ |
| service-health | 16,637 | 18,351 | 0.9066× | 0.91× | ✅ |
| websocket | 7,021 | 8,502 | 0.8258× | 0.82× | ✅ |
| timer | 205,983 | 327,438 | 0.6291× | 0.63× | ✅ |
| app | 130,399 | 141,199 | 0.9235× | 0.92× | ✅ |
| http2 | 19,938 | 21,355 | 0.9336× | 0.92× | ✅ |
| table | 222,577 | 247,216 | 0.9003× | 0.91× | ✅ |
| channel | 92,222 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,089 | 33,520 | 0.9871× | 0.98× | ✅ |
| mysql | 50,852 | 52,285 | 0.9726× | 0.97× | ✅ |
| http-client | 35,590 | 37,712 | 0.9437× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,594 | 20,589 | 0.9031× | 0.89× | ✅ |
| https | 106,891 | 109,365 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,046 | 17,834 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 361,122 | 422,100 | 0.8555× | 0.85× | ✅ |
| websocket-64k | 84,965 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,416 | 0.6549× | 0.65× | ✅ |
| upload | 417,560 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,299 | 64,818 | 0.5137× | 0.52× | ✅ |
| client | 19,037 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,284 | 25,376 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,404 | 87,855 | 0.9607× | 0.96× | ✅ |
| dns | 231,584 | 235,028 | 0.9853× | 0.99× | ✅ |
| file | 110,143 | 140,042 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
