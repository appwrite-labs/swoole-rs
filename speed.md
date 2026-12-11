# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `9fa0a8f` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,792 | 0.8805× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,754 | 0.9046× | 0.91× | ✅ |
| json | 22,147 | 23,633 | 0.9371× | 0.95× | ✅ |
| service-health | 16,506 | 18,355 | 0.8993× | 0.91× | ✅ |
| websocket | 7,001 | 8,506 | 0.8231× | 0.82× | ✅ |
| timer | 205,913 | 327,487 | 0.6288× | 0.63× | ✅ |
| app | 130,106 | 141,514 | 0.9194× | 0.92× | ✅ |
| http2 | 19,998 | 21,351 | 0.9366× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,418 | 0.9853× | 0.98× | ✅ |
| mysql | 50,717 | 52,074 | 0.9739× | 0.97× | ✅ |
| http-client | 35,544 | 37,708 | 0.9426× | 0.93× | ✅ |
| gzip | 194,689 | 197,420 | 0.9862× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,592 | 0.9921× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,922 | 0.9765× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,365 | 0.4986× | 0.5× | ✅ |
| udp | 7,730 | 8,114 | 0.9526× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,746 | 109,370 | 0.9760× | 0.98× | ✅ |
| wss | 102,117 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,899 | 17,838 | 0.8913× | 0.89× | ✅ |
| http2-concurrent | 359,839 | 422,108 | 0.8525× | 0.85× | ✅ |
| websocket-64k | 84,927 | 160,007 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,416 | 0.6510× | 0.65× | ✅ |
| upload | 417,451 | 1,260,676 | 0.3311× | 0.34× | ✅ |
| static | 33,330 | 64,836 | 0.5141× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,118 | 21,785 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,183 | 25,412 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,747 | 25,901 | 0.9168× | 0.92× | ✅ |
| curl | 84,233 | 88,058 | 0.9566× | 0.96× | ✅ |
| dns | 231,003 | 235,085 | 0.9826× | 0.99× | ✅ |
| file | 104,167 | 134,341 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
