# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,792 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,757 | 0.9109× | 0.91× | ✅ |
| json | 22,280 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,637 | 18,351 | 0.9066× | 0.91× | ✅ |
| websocket | 7,021 | 8,505 | 0.8255× | 0.82× | ✅ |
| timer | 205,957 | 327,490 | 0.6289× | 0.63× | ✅ |
| app | 130,419 | 141,567 | 0.9212× | 0.92× | ✅ |
| http2 | 19,942 | 21,351 | 0.9340× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,848 | 52,289 | 0.9725× | 0.97× | ✅ |
| http-client | 35,592 | 37,709 | 0.9439× | 0.93× | ✅ |
| gzip | 194,602 | 197,665 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,746 | 8,136 | 0.9520× | 0.95× | ✅ |
| connect | 18,594 | 20,589 | 0.9031× | 0.89× | ✅ |
| https | 106,893 | 109,369 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,250 | 0.9704× | 0.97× | ✅ |
| atomic | 51,139 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,046 | 17,836 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 360,918 | 422,108 | 0.8550× | 0.85× | ✅ |
| websocket-64k | 84,958 | 160,007 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,406 | 17,416 | 0.6549× | 0.65× | ✅ |
| upload | 417,577 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,382 | 64,901 | 0.5143× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,293 | 25,375 | 0.9180× | 0.92× | ✅ |
| sqlite | 23,894 | 25,891 | 0.9229× | 0.92× | ✅ |
| curl | 84,414 | 87,999 | 0.9593× | 0.96× | ✅ |
| dns | 231,247 | 234,687 | 0.9853× | 0.99× | ✅ |
| file | 110,150 | 140,038 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
