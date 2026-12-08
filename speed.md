# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bacfab` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,012 | 15,745 | 0.8899× | 0.89× | ✅ |
| echo-1k | 17,060 | 18,706 | 0.9120× | 0.91× | ✅ |
| json | 22,253 | 23,582 | 0.9436× | 0.95× | ✅ |
| service-health | 16,633 | 18,355 | 0.9062× | 0.91× | ✅ |
| websocket | 6,994 | 8,482 | 0.8245× | 0.82× | ✅ |
| timer | 206,045 | 327,391 | 0.6294× | 0.63× | ✅ |
| app | 130,418 | 141,502 | 0.9217× | 0.92× | ✅ |
| http2 | 19,948 | 21,351 | 0.9343× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,520 | 0.9870× | 0.98× | ✅ |
| mysql | 50,849 | 52,291 | 0.9724× | 0.97× | ✅ |
| http-client | 35,595 | 37,711 | 0.9439× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9518× | 0.95× | ✅ |
| connect | 18,594 | 20,593 | 0.9029× | 0.89× | ✅ |
| https | 106,888 | 109,369 | 0.9773× | 0.98× | ✅ |
| wss | 102,133 | 105,250 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,046 | 17,839 | 0.8995× | 0.89× | ✅ |
| http2-concurrent | 360,981 | 422,100 | 0.8552× | 0.85× | ✅ |
| websocket-64k | 84,964 | 160,008 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,407 | 17,420 | 0.6548× | 0.65× | ✅ |
| upload | 417,574 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,299 | 64,818 | 0.5137× | 0.52× | ✅ |
| client | 19,035 | 20,469 | 0.9300× | 0.93× | ✅ |
| socket | 20,251 | 21,785 | 0.9296× | 0.93× | ✅ |
| pgsql | 23,285 | 25,378 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,405 | 88,028 | 0.9589× | 0.96× | ✅ |
| dns | 230,688 | 234,673 | 0.9830× | 0.99× | ✅ |
| file | 110,145 | 140,042 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
