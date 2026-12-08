# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bacfab` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,792 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,757 | 0.9109× | 0.91× | ✅ |
| json | 22,280 | 23,633 | 0.9427× | 0.95× | ✅ |
| service-health | 16,637 | 18,351 | 0.9066× | 0.91× | ✅ |
| websocket | 7,021 | 8,509 | 0.8251× | 0.82× | ✅ |
| timer | 205,995 | 327,613 | 0.6288× | 0.63× | ✅ |
| app | 130,428 | 141,512 | 0.9217× | 0.92× | ✅ |
| http2 | 19,940 | 21,355 | 0.9337× | 0.92× | ✅ |
| table | 222,581 | 247,216 | 0.9003× | 0.91× | ✅ |
| channel | 92,225 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,852 | 52,291 | 0.9725× | 0.97× | ✅ |
| http-client | 35,589 | 37,713 | 0.9437× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9518× | 0.95× | ✅ |
| connect | 18,557 | 20,528 | 0.9040× | 0.89× | ✅ |
| https | 106,865 | 109,319 | 0.9776× | 0.98× | ✅ |
| wss | 102,110 | 105,221 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,028 | 17,793 | 0.9008× | 0.89× | ✅ |
| http2-concurrent | 358,938 | 419,444 | 0.8557× | 0.85× | ✅ |
| websocket-64k | 84,920 | 159,946 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,356 | 17,337 | 0.6550× | 0.65× | ✅ |
| upload | 417,537 | 1,260,596 | 0.3312× | 0.34× | ✅ |
| static | 33,321 | 64,840 | 0.5139× | 0.52× | ✅ |
| client | 19,037 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,293 | 25,376 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,894 | 25,891 | 0.9229× | 0.92× | ✅ |
| curl | 84,411 | 87,874 | 0.9606× | 0.96× | ✅ |
| dns | 231,072 | 234,419 | 0.9857× | 0.99× | ✅ |
| file | 110,144 | 139,971 | 0.7869× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
