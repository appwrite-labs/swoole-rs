# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bacfab` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,008 | 15,745 | 0.8897× | 0.89× | ✅ |
| echo-1k | 17,060 | 18,706 | 0.9120× | 0.91× | ✅ |
| json | 22,257 | 23,582 | 0.9438× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 6,998 | 8,482 | 0.8250× | 0.82× | ✅ |
| timer | 206,121 | 327,519 | 0.6293× | 0.63× | ✅ |
| app | 130,419 | 141,495 | 0.9217× | 0.92× | ✅ |
| http2 | 19,947 | 21,351 | 0.9342× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,089 | 33,520 | 0.9871× | 0.98× | ✅ |
| mysql | 50,835 | 52,295 | 0.9721× | 0.97× | ✅ |
| http-client | 35,592 | 37,705 | 0.9439× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9519× | 0.95× | ✅ |
| connect | 18,594 | 20,589 | 0.9031× | 0.89× | ✅ |
| https | 106,888 | 109,373 | 0.9773× | 0.98× | ✅ |
| wss | 102,133 | 105,240 | 0.9705× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,047 | 17,842 | 0.8994× | 0.89× | ✅ |
| http2-concurrent | 361,083 | 422,109 | 0.8554× | 0.85× | ✅ |
| websocket-64k | 84,958 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,416 | 0.6552× | 0.65× | ✅ |
| upload | 417,563 | 1,260,672 | 0.3312× | 0.34× | ✅ |
| static | 33,299 | 64,818 | 0.5137× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,247 | 21,786 | 0.9294× | 0.93× | ✅ |
| pgsql | 23,284 | 25,375 | 0.9176× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,405 | 88,032 | 0.9588× | 0.96× | ✅ |
| dns | 231,411 | 234,396 | 0.9873× | 0.99× | ✅ |
| file | 110,143 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
