# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b05915d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,796 | 0.8803× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,144 | 23,634 | 0.9370× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,506 | 0.8231× | 0.82× | ✅ |
| timer | 205,904 | 327,604 | 0.6285× | 0.63× | ✅ |
| app | 130,119 | 141,506 | 0.9195× | 0.92× | ✅ |
| http2 | 19,997 | 21,351 | 0.9366× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,418 | 0.9853× | 0.98× | ✅ |
| mysql | 50,714 | 52,075 | 0.9739× | 0.97× | ✅ |
| http-client | 35,511 | 37,709 | 0.9417× | 0.93× | ✅ |
| gzip | 194,696 | 197,420 | 0.9862× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,592 | 0.9921× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,922 | 0.9765× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,365 | 0.4986× | 0.5× | ✅ |
| udp | 7,730 | 8,114 | 0.9527× | 0.95× | ✅ |
| connect | 18,600 | 20,593 | 0.9032× | 0.89× | ✅ |
| https | 106,751 | 109,369 | 0.9761× | 0.98× | ✅ |
| wss | 102,117 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,899 | 17,820 | 0.8922× | 0.89× | ✅ |
| http2-concurrent | 359,806 | 422,107 | 0.8524× | 0.85× | ✅ |
| websocket-64k | 84,927 | 160,007 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,416 | 0.6509× | 0.65× | ✅ |
| upload | 417,422 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,366 | 64,872 | 0.5143× | 0.52× | ✅ |
| client | 18,908 | 20,468 | 0.9238× | 0.93× | ✅ |
| socket | 20,118 | 21,785 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,183 | 25,411 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,308 | 88,055 | 0.9574× | 0.96× | ✅ |
| dns | 231,119 | 234,459 | 0.9858× | 0.99× | ✅ |
| file | 104,162 | 134,341 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
