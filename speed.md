# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `d49688e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,041 | 15,792 | 0.8891× | 0.89× | ✅ |
| echo-1k | 17,086 | 18,754 | 0.9111× | 0.91× | ✅ |
| json | 22,279 | 23,630 | 0.9428× | 0.95× | ✅ |
| service-health | 16,636 | 18,351 | 0.9065× | 0.91× | ✅ |
| websocket | 7,017 | 8,509 | 0.8247× | 0.82× | ✅ |
| timer | 205,944 | 327,515 | 0.6288× | 0.63× | ✅ |
| app | 130,409 | 141,506 | 0.9216× | 0.92× | ✅ |
| http2 | 19,951 | 21,355 | 0.9343× | 0.92× | ✅ |
| table | 222,580 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,221 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,087 | 33,521 | 0.9871× | 0.98× | ✅ |
| mysql | 50,847 | 52,291 | 0.9724× | 0.97× | ✅ |
| http-client | 35,594 | 37,709 | 0.9439× | 0.93× | ✅ |
| gzip | 194,601 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,593 | 20,589 | 0.9031× | 0.89× | ✅ |
| https | 106,890 | 109,373 | 0.9773× | 0.98× | ✅ |
| wss | 102,132 | 105,253 | 0.9703× | 0.97× | ✅ |
| atomic | 51,142 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,050 | 17,832 | 0.9000× | 0.89× | ✅ |
| http2-concurrent | 360,690 | 422,111 | 0.8545× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,011 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,419 | 0.6550× | 0.65× | ✅ |
| upload | 417,573 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,327 | 64,847 | 0.5139× | 0.52× | ✅ |
| client | 19,032 | 20,468 | 0.9299× | 0.93× | ✅ |
| socket | 20,250 | 21,785 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,285 | 25,376 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,885 | 25,891 | 0.9225× | 0.92× | ✅ |
| curl | 84,406 | 87,791 | 0.9614× | 0.96× | ✅ |
| dns | 231,611 | 234,409 | 0.9881× | 0.99× | ✅ |
| file | 110,152 | 140,042 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
