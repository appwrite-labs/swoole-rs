# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,792 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,754 | 0.9111× | 0.91× | ✅ |
| json | 22,280 | 23,630 | 0.9429× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 7,021 | 8,505 | 0.8255× | 0.82× | ✅ |
| timer | 206,082 | 327,540 | 0.6292× | 0.63× | ✅ |
| app | 130,408 | 141,517 | 0.9215× | 0.92× | ✅ |
| http2 | 19,943 | 21,352 | 0.9340× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,521 | 0.9870× | 0.98× | ✅ |
| mysql | 50,840 | 52,292 | 0.9722× | 0.97× | ✅ |
| http-client | 35,592 | 37,704 | 0.9440× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9519× | 0.95× | ✅ |
| connect | 18,554 | 20,528 | 0.9038× | 0.89× | ✅ |
| https | 106,870 | 109,310 | 0.9777× | 0.98× | ✅ |
| wss | 102,110 | 105,230 | 0.9703× | 0.97× | ✅ |
| atomic | 51,143 | 51,700 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,028 | 17,789 | 0.9010× | 0.89× | ✅ |
| http2-concurrent | 358,973 | 419,445 | 0.8558× | 0.85× | ✅ |
| websocket-64k | 84,922 | 159,950 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,340 | 0.6549× | 0.65× | ✅ |
| upload | 417,537 | 1,260,597 | 0.3312× | 0.34× | ✅ |
| static | 33,397 | 64,916 | 0.5145× | 0.52× | ✅ |
| client | 19,033 | 20,468 | 0.9299× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,285 | 25,376 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,407 | 88,028 | 0.9589× | 0.96× | ✅ |
| dns | 231,291 | 234,674 | 0.9856× | 0.99× | ✅ |
| file | 110,142 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
