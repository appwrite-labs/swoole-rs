# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `245cf64` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,035 | 15,792 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,087 | 18,757 | 0.9109× | 0.91× | ✅ |
| json | 22,276 | 23,633 | 0.9426× | 0.95× | ✅ |
| service-health | 16,637 | 18,355 | 0.9064× | 0.91× | ✅ |
| websocket | 7,017 | 8,509 | 0.8246× | 0.82× | ✅ |
| timer | 206,003 | 327,692 | 0.6286× | 0.63× | ✅ |
| app | 130,421 | 141,511 | 0.9216× | 0.92× | ✅ |
| http2 | 19,951 | 21,354 | 0.9343× | 0.92× | ✅ |
| table | 222,581 | 247,216 | 0.9003× | 0.91× | ✅ |
| channel | 92,222 | 101,622 | 0.9075× | 0.9× | ✅ |
| task | 33,089 | 33,521 | 0.9871× | 0.98× | ✅ |
| mysql | 50,848 | 52,285 | 0.9725× | 0.97× | ✅ |
| http-client | 35,599 | 37,712 | 0.9440× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,745 | 8,136 | 0.9520× | 0.95× | ✅ |
| connect | 18,591 | 20,593 | 0.9028× | 0.89× | ✅ |
| https | 106,893 | 109,361 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,050 | 17,839 | 0.8997× | 0.89× | ✅ |
| http2-concurrent | 361,055 | 422,110 | 0.8554× | 0.85× | ✅ |
| websocket-64k | 84,962 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,416 | 0.6552× | 0.65× | ✅ |
| upload | 417,577 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,308 | 64,827 | 0.5138× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9300× | 0.93× | ✅ |
| socket | 20,247 | 21,786 | 0.9294× | 0.93× | ✅ |
| pgsql | 23,285 | 25,372 | 0.9177× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,406 | 88,029 | 0.9588× | 0.96× | ✅ |
| dns | 231,228 | 234,465 | 0.9862× | 0.99× | ✅ |
| file | 110,142 | 140,039 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
